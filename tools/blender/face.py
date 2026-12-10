"""A head from the donor basemesh, fitted to a character's head box.

The donor is `donor/cgc_character_female_basemesh.blend` ("Female Body Character
Basemesh" by cgcookie, Blend Swap #26312, CC BY 3.0; see donor/CREDITS.md). Its head
has modelled lids, a nose with nostrils, lips and ears. `sculpted_head` cuts the head
off at the jaw, closes the cut, scales it to our head box, reshapes it, gives the eye
openings an inner rim and subdivides it. It also reports where the features ended up,
so the face paint, the eyeballs and the lids can be put in the same places.
"""
import os, math
import math
import bpy, bmesh
import numpy as np
from mathutils import Vector
from lib import B, G, Piece, ellipsoid, to_object

PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "donor", "cgc_character_female_basemesh.blend")
# The donor's skull in its own units: half width without the ears, chin, crown, front, back.
SRC = dict(half=0.335, chin=6.76, crown=7.80, front=-0.45, back=0.47)


def _loops(bm):
    """The open edges of the mesh, grouped into loops."""
    seen, out = set(), []
    for e in bm.edges:
        if not e.is_boundary or e in seen:
            continue
        loop, stack = [], [e]
        while stack:
            x = stack.pop()
            if x in seen:
                continue
            seen.add(x)
            loop.append(x)
            for v in x.verts:
                stack += [y for y in v.link_edges if y.is_boundary and y not in seen]
        out.append(loop)
    return out


def tuck_nape(ob, radius=0.046, rise=0.06, front=-0.045):
    """Draws the underside of the head, behind the chin, in to the neck's width, so
    the back of the jaw runs into the neck with no ledge."""
    cos = [G(v.co) for v in ob.data.vertices]
    low = min(p[1] for p in cos)
    for v, p in zip(ob.data.vertices, cos):
        k = min(1.0, max(0.0, (low + rise - p[1]) / rise))
        k = k * k * (3 - 2 * k) * min(1.0, max(0.0, (p[2] - front) / 0.04))
        r = math.hypot(p[0], p[2])
        if k > 0 and r > radius:
            f = 1 + (radius / r - 1) * k
            v.co = B((p[0] * f, p[1], p[2] * f))
    ob.data.update()


def sculpted_head(name, c, w, h, d, eye_open=1.35, eye_wide=1.0, full=0.0, nose=1.0, nose_wide=1.0, lips=1.0, soften=0.0, smooth=0, levels=0):
    """Returns (object, marks). The head box is centred on c: w wide, h high, d deep.

    eye_open, eye_wide: scale of the eye openings. full: rounder cheeks and jaw.
    nose, lips: how far the nose and the lips stand out. nose_wide: the nose's width.
    smooth: passes that ease the folds from the nose to the mouth. soften: pulls the cheekbones
    and brow ridge in toward a smooth young face.
    marks: eye (x, y, z, half width, half height), upper and lower (the lid edges as
    lists of (x, y) on the right eye), in the game's axes."""
    with bpy.data.libraries.load(PATH) as (src, dst):
        dst.objects = ["female_body_basemesh"]
    ob = dst.objects[0]
    bpy.context.collection.objects.link(ob)
    for m in list(ob.modifiers):
        if m.type == 'SUBSURF':
            ob.modifiers.remove(m)
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), depsgraph=dg)
    world = ob.matrix_world.copy()
    bpy.data.objects.remove(ob)
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.transform(world)
    # Cut under the jaw: the cut rises from the chin to the nape. It keeps the top of
    # the neck on the head, so the jaw runs into the neck with no step behind it.
    def below(p):
        return p.z < 6.67 + 0.13 * max(0.0, min(1.0, (p.y + 0.1) / 0.45))
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if below(v.co)], context='VERTS')
    # Donor axes (x, y front is negative, z up) to head units: x across, y up, z front negative.
    S = SRC
    for v in bm.verts:
        x, y, z = v.co
        v.co = Vector((-x / S["half"] * 0.5, (z - S["chin"]) / (S["crown"] - S["chin"]) - 0.5, (y - S["front"]) / (S["back"] - S["front"]) - 0.46))
    loops = _loops(bm)
    eyes = [l for l in loops if len(l) == 14]
    rest = [e for l in loops if len(l) != 14 for e in l]
    bmesh.ops.holes_fill(bm, edges=rest, sides=0)

    def centre(loop):
        p = np.array([v.co[:] for e in loop for v in e.verts])
        return p.mean(axis=0), p
    # Reshape, in head units.
    ec = [centre(l)[0] for l in eyes]
    ex, ey = abs(ec[0][0]), ec[0][1]
    for v in bm.verts:
        x, y, z = v.co
        s = 1 if x >= 0 else -1
        # Open the eyes: stretch round each eye's centre, fading out with distance.
        dx, dy = x - s * ex, y - ey
        k = math.exp(-((dx / 0.16) ** 2 + (dy / 0.075) ** 2))
        x = s * ex + dx * (1 + (eye_wide - 1) * k)
        y = ey + dy * (1 + (eye_open - 1) * k)
        front = max(0.0, min(1.0, (-z - 0.1) / 0.25))
        # The donor's skull is wide at the temples: bring it in under the hair.
        t = max(0.0, min(1.0, (y - 0.05) / 0.3))
        x *= 1 - 0.1 * t * t * (3 - 2 * t)
        # The nose and lips stand out from the middle of the face.
        mid = math.exp(-(x / 0.09) ** 2)
        if nose != 1.0:
            k = mid * math.exp(-((y + 0.1) / 0.1) ** 2) * front
            z = z + (z + 0.42) * (nose - 1) * k if z < -0.42 else z
        if nose_wide != 1.0:
            x *= 1 + (nose_wide - 1) * math.exp(-(x / 0.12) ** 2) * math.exp(-((y + 0.12) / 0.07) ** 2) * front
        if lips != 1.0:
            k = math.exp(-(x / 0.13) ** 2) * math.exp(-((y + 0.27) / 0.045) ** 2) * front
            z -= 0.02 * (lips - 1) * k
        # Rounder cheeks and jaw.
        if full:
            k = math.exp(-((y + 0.25) / 0.2) ** 2) * (0.4 + 0.6 * front)
            x *= 1 + 0.16 * full * k * min(1.0, abs(x) / 0.2)
            z -= 0.03 * full * k * math.exp(-((abs(x) - 0.22) / 0.12) ** 2) * front
        if soften:
            # Fill the hollow under the cheekbone and ease the brow ridge back.
            k = math.exp(-((abs(x) - 0.27) / 0.1) ** 2) * math.exp(-((y + 0.12) / 0.12) ** 2) * front
            z -= 0.025 * soften * k
            k = math.exp(-(x / 0.3) ** 2) * math.exp(-((y - 0.13) / 0.05) ** 2) * front
            z += 0.02 * soften * k
        v.co = Vector((x, y, z))
    if smooth:
        def fold(p):
            return 0.06 < abs(p.x) < 0.34 and -0.42 < p.y < -0.03 and p.z < -0.15
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if fold(v.co) and not v.is_boundary], factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)
        for _ in range(smooth - 1):
            bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if fold(v.co) and not v.is_boundary], factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    # An inner rim for each eye opening, so nothing shows past the lids.
    marks = {}
    for l in eyes:
        mid, pts = centre(l)
        r = bmesh.ops.extrude_edge_only(bm, edges=l)
        for v in [g for g in r["geom"] if isinstance(g, bmesh.types.BMVert)]:
            v.co = Vector((mid[0] + (v.co.x - mid[0]) * 1.12, mid[1] + (v.co.y - mid[1]) * 1.25, v.co.z + 0.05))
        if mid[0] > 0:
            marks["_eye"] = (mid, pts)
    # Head units to metres in the game's axes, then to Blender's.
    def out(p):
        return np.array((c[0] + p[0] * w, c[1] + p[1] * h, c[2] + p[2] * d))
    mid, pts = marks.pop("_eye")
    pts = np.array([out(p) for p in pts])
    m = out(mid)
    half_w, half_h = (pts[:, 0].max() - pts[:, 0].min()) / 2, (pts[:, 1].max() - pts[:, 1].min()) / 2
    marks["eye"] = (float(m[0]), float(m[1]), float(pts[:, 2].mean()), float(half_w), float(half_h))
    order = pts[np.argsort(pts[:, 0])]
    uniq = [order[0]]
    for p in order[1:]:
        if np.linalg.norm(p - uniq[-1]) > 1e-6:
            uniq.append(p)
    uniq = np.array(uniq)
    # Split the loop into its upper and lower edge by the line between the corners.
    a, b = uniq[0], uniq[-1]
    line = lambda p: a[1] + (b[1] - a[1]) * (p[0] - a[0]) / (b[0] - a[0])
    marks["upper"] = [(float(a[0]), float(a[1]))] + [(float(p[0]), float(p[1])) for p in uniq[1:-1] if p[1] > line(p)] + [(float(b[0]), float(b[1]))]
    marks["lower"] = [(float(a[0]), float(a[1]))] + [(float(p[0]), float(p[1])) for p in uniq[1:-1] if p[1] <= line(p)] + [(float(b[0]), float(b[1]))]
    for v in bm.verts:
        v.co = B(out(v.co))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me2 = bpy.data.meshes.new(name)
    bm.to_mesh(me2)
    bm.free()
    head = bpy.data.objects.new(name, me2)
    bpy.context.collection.objects.link(head)
    if levels:
        mod = head.modifiers.new("smooth", 'SUBSURF')
        mod.levels = mod.render_levels = levels
        dg = bpy.context.evaluated_depsgraph_get()
        fine = bpy.data.meshes.new_from_object(head.evaluated_get(dg), depsgraph=dg)
        head.modifiers.clear()
        head.data = fine
    for p in head.data.polygons:
        p.use_smooth = True
    return head, marks


def eyeball(marks, sx, back=0.004, grow=1.18):
    """An eyeball behind the opening on side sx, and the (centre, radii) it was made with."""
    x, y, z, hw, hh = marks["eye"]
    r = (hw * grow, max(hh * 1.9, hw * 0.72), hw * 0.8)
    cen = (sx * x, y, z + back + r[2] * 0.62)
    return ellipsoid(cen, r, seg=12, rings=8), cen, r


def lid_patch(marks, sx, cen, r, lift=0.0012, rings=3, seg=12):
    """A closed lid: a cap that lies just in front of the eyeball and covers the opening."""
    x, y, z, hw, hh = marks["eye"]
    rx, ry = hw * 1.12, hh * 1.5
    def on(u, v):
        px, py = sx * x + u * rx, y + v * ry
        k = 1 - ((px - cen[0]) / (r[0] + lift)) ** 2 - ((py - cen[1]) / (r[1] + lift)) ** 2
        return (px, py, cen[2] - (r[2] + lift) * math.sqrt(max(k, 0.02)))
    verts, st, faces = [on(0, 0)], [(0.5, 0.5)], []
    for i in range(1, rings + 1):
        for j in range(seg):
            a = 2 * math.pi * j / seg
            u, v = math.cos(a) * i / rings, math.sin(a) * i / rings
            verts.append(on(u, v))
            st.append((0.5 + u / 2, 0.5 + v / 2))
    for j in range(seg):
        faces.append((0, 1 + (j + 1) % seg, 1 + j))
    for i in range(rings - 1):
        for j in range(seg):
            a, b = 1 + i * seg + j, 1 + i * seg + (j + 1) % seg
            faces.append((a, b, b + seg, a + seg))
    return Piece(verts, faces, st)
