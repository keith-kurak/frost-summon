"""A body from the donor model, fitted to a character's rig.

The donor is `donor/LowPolyGirl.blend` ("LowPoly Girl + Rigs", Blend Swap #90993,
CC BY 3.0; see donor/CREDITS.md). It is a bare body of a few hundred vertices with
painted bone weights. `donor_body` moves its bones onto ours, carries the skin along
by those weights, renames the weights to our bones, cuts off what we model ourselves
(the head, hands and feet) and subdivides what is left into a smooth skin.
"""
import os
import bpy
import numpy as np
from lib import B, G

PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "donor", "LowPolyGirl.blend")
TORSO = ("Hips", "Spine", "Spine2", "Spine3", "Neck", "Neck2", "Head")
# Donor bones that move with another: (leader, True when they hang off its far end).
FOLLOW = {"shoulder": ("Spine3", False), "breast": ("Spine3", False), "hand": ("forearm", True), "foot": ("shin", True), "toe": ("shin", True)}


def _load():
    with bpy.data.libraries.load(PATH) as (src, dst):
        dst.objects = ["Cylinder", "metarig"]
    ob, arm = dst.objects
    for o in (ob, arm):
        bpy.context.collection.objects.link(o)
    for m in list(ob.modifiers):
        if m.type == 'ARMATURE':
            ob.modifiers.remove(m)
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
    m = arm.matrix_world.inverted() @ ob.matrix_world
    # The donor faces Blender's -y; the game's face looks along -z.
    co = np.array([(-p[0], p[2], p[1]) for p in (m @ v.co for v in me.vertices)])
    names = [g.name for g in ob.vertex_groups]
    w = {}
    for v in me.vertices:
        for e in v.groups:
            n = names[e.group]
            if not n.startswith("Bone"):
                w.setdefault(n, np.zeros(len(co)))[v.index] = e.weight
    total = sum(w.values())
    w = {n: a / total for n, a in w.items()}
    faces = [tuple(p.vertices) for p in me.polygons]
    bones = {b.name: (np.array((-b.head_local[0], b.head_local[2], b.head_local[1])), np.array((-b.tail_local[0], b.tail_local[2], b.tail_local[1]))) for b in arm.data.bones}
    bpy.data.objects.remove(ob)
    bpy.data.objects.remove(arm)
    return co, faces, w, bones


def _turn(a, b):
    """The smallest rotation that takes unit a to unit b."""
    v, c = np.cross(a, b), float(a @ b)
    if np.linalg.norm(v) < 1e-9:
        return np.eye(3)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def slim_neck(co, y0, y1, radius):
    """Narrows the top of the neck to `radius` between heights y0 and y1, so its cut
    end stays inside the head when the head tips."""
    x, y, z = co[:, 0], co[:, 1], co[:, 2]
    ring = (np.abs(y - y0) < 0.02) & (np.abs(x) < 0.09)
    zc = 0.5 * (z[ring].min() + z[ring].max())
    k = np.clip((y - y0) / (y1 - y0), 0, 1)
    k = k * k * (3 - 2 * k) * (np.abs(x) < 0.12)
    r = np.maximum(np.sqrt(x ** 2 + (z - zc) ** 2), 1e-6)
    f = 1 + (np.minimum(1.0, radius / r) - 1) * k
    return np.stack([x * f, y, zc + (z - zc) * f], axis=1)


def donor_body(name, heights, limbs, groups, wide=1.0, deep=1.0, forward=0.0, arm=1.0, leg=1.0, cut=("Head", "hand", "foot", "toe"), levels=1, shape=None, thin=None, where=None):
    """The fitted body as an object with our bones' vertex groups.

    heights: donor torso bone -> (y of its head, y of its tail) on our figure.
    limbs: donor limb bone (upper_arm, forearm, thigh, shin) -> {"L": (head, tail), "R": ...},
           where L is our left (x < 0).
    groups: donor bone (without .L/.R) -> our bone, or (below, above, y0, y1) to split
            it by height, or [(bone, part), ...] to share it; `{}` in a name becomes l or r.
    wide, deep: the torso's scale across and front to back; arm, leg: limb thickness.
    shape(co) may move the fitted cage's vertices before it is subdivided.
    thin: if given, the subdivided skin is thinned to about this many triangles;
          where(co) picks the vertices that may go (all of them if it is None).
    """
    co, faces, w, bones = _load()
    zc = 0.5 * (co[:, 2].min() + co[:, 2].max()) if forward is None else -forward
    xf = {}
    for n in TORSO:
        (h, t), (y0, y1) = bones[n], heights[n]
        xf[n] = (np.diag((wide, (y1 - y0) / (t[1] - h[1]), deep)), np.array((0.0, h[1], zc)), np.array((0.0, y0, 0.0)))
    # An arm belongs in its socket on the torso: a shoulder joint that is put
    # elsewhere slides the arm over the body and leaves a hollow beside it.
    for n in ("upper_arm.L", "upper_arm.R"):
        if "upper_arm" in limbs:
            m, h, t = xf["Spine3"]
            socket = t + (bones[n][0] - h) @ m.T
            given = np.array(limbs["upper_arm"][n[-1]][0], float)
            if np.linalg.norm(socket - given) > 0.012:
                print(f"WARNING {name}: {n} starts at {np.round(given, 3)}, its socket is at {np.round(socket, 3)}")
    turns = {}
    for stem, sides in limbs.items():
        thick = arm if "arm" in stem else leg
        for s, (th, tt) in sides.items():
            n = f"{stem}.{s}"
            h, t = bones[n]
            th, tt = np.array(th, float), np.array(tt, float)
            a, b = (t - h) / np.linalg.norm(t - h), (tt - th) / np.linalg.norm(tt - th)
            r = _turn(a, b)
            k = np.linalg.norm(tt - th) / np.linalg.norm(t - h)
            xf[n] = (r @ (thick * np.eye(3) + (k - thick) * np.outer(a, a)), h, th)
            turns[n] = (r * thick, t, tt)
    for n in w:
        if n in xf:
            continue
        stem, _, s = n.partition(".")
        s = s[:1]
        lead, far = FOLLOW.get(stem, ("Hips", False))
        # A limb that this figure does not pose stays with the hips.
        xf[n] = turns.get(f"{lead}.{s}", xf["Hips"]) if far else xf[lead]
    out = np.zeros_like(co)
    for n, a in w.items():
        m, h, t = xf[n]
        out += a[:, None] * (t + (co - h) @ m.T)
    if shape:
        out = shape(out)

    gone = sum(a for n, a in w.items() if n.split(".")[0] in cut)
    faces = [f for f in faces if np.mean(gone[list(f)]) < 0.5]
    used = sorted({i for f in faces for i in f})
    at = {i: k for k, i in enumerate(used)}
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(B(out[i])) for i in used], [], [tuple(at[i] for i in f) for f in faces])
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    ours = {}
    for n, a in w.items():
        stem, _, s = n.partition(".")
        side = {"L": "l", "R": "r"}.get(s[:1], "")
        g = groups[stem]
        if isinstance(g, list):
            # Shared: [(bone, part), ...].
            for bone, part in g:
                bone = bone.format(side)
                ours[bone] = ours.get(bone, 0) + a * part
        elif isinstance(g, tuple):
            below, above, y0, y1 = g
            k = np.clip((out[:, 1] - y0) / (y1 - y0), 0, 1)
            k = k * k * (3 - 2 * k)
            for bone, part in ((below, a * (1 - k)), (above, a * k)):
                ours[bone] = ours.get(bone, 0) + part
        else:
            bone = g.format(side)
            ours[bone] = ours.get(bone, 0) + a
    for bone, a in ours.items():
        g = ob.vertex_groups.new(name=bone)
        for i in used:
            if a[i] > 0.003:
                g.add([at[i]], float(a[i]), 'REPLACE')
    if levels:
        m = ob.modifiers.new("smooth", 'SUBSURF')
        m.levels = m.render_levels = levels
        dg = bpy.context.evaluated_depsgraph_get()
        fine = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
        ob.modifiers.clear()
        ob.data = fine
    if thin:
        count = sum(len(p.vertices) - 2 for p in ob.data.polygons)
        m = ob.modifiers.new("decimate", 'DECIMATE')
        m.ratio = min(1.0, thin / max(count, 1))
        m.use_symmetry = True
        m.symmetry_axis = 'X'
        if where:
            g = ob.vertex_groups.new(name="thin")
            for v in ob.data.vertices:
                if where(G(v.co)):
                    g.add([v.index], 1.0, 'REPLACE')
            m.vertex_group = "thin"
        dg = bpy.context.evaluated_depsgraph_get()
        less = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
        ob.modifiers.clear()
        ob.data = less
        if where:
            ob.vertex_groups.remove(ob.vertex_groups["thin"])
    for p in ob.data.polygons:
        p.use_smooth = True
    return ob
