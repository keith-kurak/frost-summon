"""Shared kit for the character scripts: clay pieces, texture painting, rigging, export.

All positions are in the game's axes (x right, y up, the face looks along -z) and
metres. `B` converts a point to Blender's axes on the way in.
"""
import bpy, bmesh, math
import numpy as np
from mathutils import Vector, Quaternion


def B(p):
    return Vector((p[0], -p[2], p[1]))


def G(v):
    return np.array([v[0], v[2], -v[1]])


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


# ---------------------------------------------------------------- pieces
class Piece:
    """Vertices (N,3), faces, and per-vertex loft parameters (around, along)."""

    def __init__(self, verts, faces, st=None):
        self.verts = np.array(verts, float)
        self.faces = faces
        self.st = np.zeros((len(self.verts), 2)) if st is None else np.array(st, float)

    def turn(self, pivot, axis, degrees):
        q = Quaternion(Vector(axis), math.radians(degrees)).to_matrix()
        m = np.array(q)
        self.verts = (self.verts - pivot) @ m.T + pivot
        return self

    def move(self, d):
        self.verts = self.verts + np.array(d, float)
        return self

    def mirror(self):
        v = self.verts.copy()
        v[:, 0] *= -1
        return Piece(v, [tuple(reversed(f)) for f in self.faces], self.st.copy())


def ellipsoid(c, r, seg=20, rings=12):
    verts, faces = [], []
    verts.append((c[0], c[1] + r[1], c[2]))
    for i in range(1, rings):
        a = math.pi * i / rings
        for j in range(seg):
            b = 2 * math.pi * j / seg
            verts.append((c[0] + r[0] * math.sin(a) * math.cos(b), c[1] + r[1] * math.cos(a), c[2] + r[2] * math.sin(a) * math.sin(b)))
    verts.append((c[0], c[1] - r[1], c[2]))
    for j in range(seg):
        faces.append((0, 1 + (j + 1) % seg, 1 + j))
    for i in range(rings - 2):
        for j in range(seg):
            a, b = 1 + i * seg + j, 1 + i * seg + (j + 1) % seg
            faces.append((a, b, b + seg, a + seg))
    last = len(verts) - 1
    base = 1 + (rings - 2) * seg
    for j in range(seg):
        faces.append((last, base + j, base + (j + 1) % seg))
    return Piece(verts, faces)


def tube(rings, sides=16, U=(1, 0, 0), V=(0, 0, 1), power=2.0, cap=True, shape=None):
    """A loft through `rings` of (centre, a, b): half-widths along U and V.

    Each ring has sides+1 vertices so a texture can wrap; `st` is (around, along).
    `shape(k, s)` may scale the radius of ring k at turn s (0 to 1).
    """
    U, V = np.array(U, float), np.array(V, float)
    verts, st, faces = [], [], []
    n = len(rings)
    for k, (c, a, b) in enumerate(rings):
        c = np.array(c, float)
        for j in range(sides + 1):
            s = j / sides
            ang = 2 * math.pi * s
            cs, sn = math.cos(ang), math.sin(ang)
            e = 2.0 / power
            cs = math.copysign(abs(cs) ** e, cs)
            sn = math.copysign(abs(sn) ** e, sn)
            m = shape(k, s) if shape else 1.0
            verts.append(c + U * a * cs * m + V * b * sn * m)
            st.append((s, k / (n - 1)))
    w = sides + 1
    # U x V decides which way the faces look; keep them outward.
    flip = np.dot(np.cross(U, V), np.array(rings[-1][0], float) - np.array(rings[0][0], float)) > 0
    for k in range(n - 1):
        for j in range(sides):
            a, b = k * w + j, k * w + j + 1
            f = (a, b, b + w, a + w)
            faces.append(f if flip else tuple(reversed(f)))
    if cap:
        for k, rev in ((0, False), (n - 1, True)):
            verts.append(np.array(rings[k][0], float))
            st.append((0.5, k / (n - 1)))
            ci = len(verts) - 1
            for j in range(sides):
                f = (ci, k * w + j + 1, k * w + j) if not rev else (ci, k * w + j, k * w + j + 1)
                faces.append(f if flip else tuple(reversed(f)))
    return Piece(verts, faces, st)


def join(pieces):
    verts, faces, st, at = [], [], [], 0
    for p in pieces:
        verts.append(p.verts)
        st.append(p.st)
        faces += [tuple(i + at for i in f) for f in p.faces]
        at += len(p.verts)
    return Piece(np.vstack(verts), faces, np.vstack(st))


def to_object(name, piece):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(B(v)) for v in piece.verts], [], piece.faces)
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    ob["st"] = 1
    att = me.attributes.new("st", 'FLOAT2', 'POINT')
    att.data.foreach_set("vector", piece.st.ravel())
    for p in me.polygons:
        p.use_smooth = True
    return ob


def clay(name, pieces, voxel=0.008, smooth=6, faces=4000, cut=None, mirror=True, polish=0):
    """Fuses closed pieces into one smooth skin; `cut` pieces are carved out of it.

    `faces=None` keeps the even grid the remesh makes, which shades without the small
    bumps that thinning leaves; `polish` smooths again after thinning."""
    ob = to_object(name, join(pieces))
    m = ob.modifiers.new("remesh", 'REMESH')
    m.mode = 'VOXEL'
    m.voxel_size = voxel
    m.use_smooth_shade = True
    cutter = None
    if cut:
        cutter = to_object(name + "-cut", join(cut))
        r = cutter.modifiers.new("remesh", 'REMESH')
        r.mode = 'VOXEL'
        r.voxel_size = voxel
        b = ob.modifiers.new("cut", 'BOOLEAN')
        b.operation = 'DIFFERENCE'
        b.object = cutter
        b.solver = 'EXACT'
    s = ob.modifiers.new("smooth", 'SMOOTH')
    s.factor = 0.5
    s.iterations = smooth
    dg = bpy.context.evaluated_depsgraph_get()
    count = len(ob.evaluated_get(dg).data.polygons) * 2
    if faces:
        d = ob.modifiers.new("decimate", 'DECIMATE')
        d.ratio = min(1.0, faces / max(count, 1))
        d.use_symmetry = mirror
        d.symmetry_axis = 'X'
    if polish:
        s2 = ob.modifiers.new("polish", 'SMOOTH')
        s2.factor = 0.5
        s2.iterations = polish
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
    ob.modifiers.clear()
    ob.data = me
    if cutter:
        bpy.data.objects.remove(cutter)
    for p in me.polygons:
        p.use_smooth = True
    return ob


def shell(name, body, inside, lift=0.005):
    """A garment cut from `body`'s skin: the part where inside(position, normal) > 0,
    lifted off the skin, with a rim so its edge has thickness.

    The cut follows the line inside = 0, not the edges of the faces: each vertex just
    outside slides along the mesh to that line. The shell keeps the body's weights."""
    ob = body.copy()
    ob.data = body.data.copy()
    ob.name = name
    bpy.context.collection.objects.link(ob)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.normal_update()
    deform = bm.verts.layers.deform.verify()
    d = {v: float(inside(G(v.co), G(v.normal))) for v in bm.verts}
    out = {v: v.normal.copy() for v in bm.verts}
    moves = {}
    for v in bm.verts:
        if d[v] > 0:
            continue
        best = None
        for f in v.link_faces:
            for o in f.verts:
                if d[o] > 0 and (best is None or d[o] > d[best]):
                    best = o
        if best is not None:
            t = min(0.95, d[v] / (d[v] - d[best]))
            moves[v] = v.co.lerp(best.co, t)
            # Its weights slide with it, or the edge would tear when a joint turns.
            a, b = dict(v[deform].items()), dict(best[deform].items())
            v[deform].clear()
            for g in set(a) | set(b):
                v[deform][g] = (1 - t) * a.get(g, 0.0) + t * b.get(g, 0.0)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if not any(d[v] > 0 for v in f.verts)], context='FACES')
    for v in bm.verts:
        v.co = moves.get(v, v.co) + out[v] * lift
    # A vertex that slid almost onto its neighbour leaves a sliver, which shades as a dark slit.
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0015)
    bmesh.ops.dissolve_degenerate(bm, dist=0.0005, edges=bm.edges)
    bm.to_mesh(ob.data)
    bm.free()
    m = ob.modifiers.new("thick", 'SOLIDIFY')
    m.thickness = lift * 0.9
    m.offset = -1
    m.use_rim = True
    m.use_rim_only = True
    # The rim takes the second material slot, which is how it is found again below.
    ob.data.materials.clear()
    for k in range(2):
        ob.data.materials.append(bpy.data.materials.new(f"{name}-{k}"))
    m.material_offset_rim = 1
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
    ob.modifiers.clear()
    ob.data = me
    # The rim is flat, so the cloth's shading does not bend round its edge.
    for p in me.polygons:
        p.use_smooth = p.material_index == 0
    return ob


def hide_under(body, inside, margin=0.02):
    """Removes the skin that a garment covers: the faces of `body` whose vertices
    are all more than `margin` inside it, by the garment's inside(position, normal).
    The skin there is never seen, and it cannot show through the cloth."""
    bm = bmesh.new()
    bm.from_mesh(body.data)
    bm.normal_update()
    deep = {v: float(inside(G(v.co), G(v.normal))) > margin for v in bm.verts}
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if all(deep[v] for v in f.verts)], context='FACES')
    bm.to_mesh(body.data)
    bm.free()


def girth(ob, y, band=0.012, limit=0.3):
    """The body's half width, and its front and back z, in a thin slice at height y."""
    co = coords(ob)
    s = co[(np.abs(co[:, 1] - y) < band) & (np.abs(co[:, 0]) < limit)]
    return float(np.abs(s[:, 0]).max()), float(s[:, 2].min()), float(s[:, 2].max())


def stays(ob, movers, home, keep=0.2):
    """Cloth does not stretch with a limb: each vertex keeps only `keep` of its
    weight on the `movers` bones, and the rest goes to `home`. `keep` may be a
    function of the vertex's position. Do it to the skin before a garment is cut
    from it, so the two move alike and the skin does not come through."""
    part = keep if callable(keep) else (lambda p: keep)
    groups = {g.name: g for g in ob.vertex_groups}
    to = groups.get(home) or ob.vertex_groups.new(name=home)
    for v in ob.data.vertices:
        moved, keep = 0.0, None
        for e in list(v.groups):
            n = ob.vertex_groups[e.group].name
            if n in movers:
                keep = part(G(v.co)) if keep is None else keep
                moved += e.weight * (1 - keep)
                ob.vertex_groups[e.group].add([v.index], e.weight * keep, 'REPLACE')
        if moved > 0:
            to.add([v.index], moved, 'ADD')


def skin_patch(ob, centre, rx, ry, lift=0.0012, rings=5, seg=16):
    """A thin patch that lies on `ob`'s front surface: an ellipse round `centre` (x, y)."""
    def on(x, y):
        ok, loc, _, _ = ob.ray_cast(B((x, y, -1.0)), B((0, 0, 1)))
        return (x, y, (G(loc)[2] if ok else 0.0) - lift)
    verts, st, faces = [on(centre[0], centre[1])], [(0.5, 0.5)], []
    for r in range(1, rings + 1):
        for j in range(seg):
            a = 2 * math.pi * j / seg
            u, v = math.cos(a) * r / rings, math.sin(a) * r / rings
            verts.append(on(centre[0] + u * rx, centre[1] + v * ry))
            st.append((0.5 + u / 2, 0.5 + v / 2))
    for j in range(seg):
        faces.append((0, 1 + (j + 1) % seg, 1 + j))
    for r in range(rings - 1):
        for j in range(seg):
            a, b = 1 + r * seg + j, 1 + r * seg + (j + 1) % seg
            faces.append((a, b, b + seg, a + seg))
    return Piece(verts, faces, st)


def coords(ob):
    """The object's vertices in the game's axes."""
    n = len(ob.data.vertices)
    a = np.zeros(n * 3)
    ob.data.vertices.foreach_get("co", a)
    a = a.reshape(n, 3)
    return np.stack([a[:, 0], a[:, 2], -a[:, 1]], axis=1)


def uv_by(ob, fn):
    """Sets each face corner's UV: fn(centroid, normal, position, st) in game axes."""
    me = ob.data
    uv = me.uv_layers.get("UVMap") or me.uv_layers.new(name="UVMap")
    co = coords(ob)
    st = np.zeros(len(me.vertices) * 2)
    if "st" in me.attributes and len(me.attributes["st"].data) == len(me.vertices):
        me.attributes["st"].data.foreach_get("vector", st)
    st = st.reshape(-1, 2)
    for p in me.polygons:
        c = G(p.center)
        n = G(p.normal)
        for li in p.loop_indices:
            vi = me.loops[li].vertex_index
            uv.data[li].uv = fn(c, n, co[vi], st[vi])


# ---------------------------------------------------------------- texture
class Atlas:
    def __init__(self, size=2048):
        self.size = size
        self.px = np.zeros((size, size, 3), np.float32)
        self.rects = {}

    def rect(self, name, u0, v0, u1, v1):
        self.rects[name] = (u0, v0, u1, v1)
        return name

    def grid(self, name):
        """The rect's pixels and their (s, t) from 0 to 1."""
        u0, v0, u1, v1 = self.rects[name]
        x0, x1, y0, y1 = int(u0 * self.size), int(u1 * self.size), int(v0 * self.size), int(v1 * self.size)
        view = self.px[y0:y1, x0:x1]
        s = (np.arange(x1 - x0) + 0.5) / (x1 - x0)
        t = (np.arange(y1 - y0) + 0.5) / (y1 - y0)
        S, T = np.meshgrid(s, t)
        return view, S, T

    def uv(self, name, s, t, pad=0.012):
        u0, v0, u1, v1 = self.rects[name]
        s = min(max(s, pad), 1 - pad)
        t = min(max(t, pad), 1 - pad)
        return (u0 + (u1 - u0) * s, v0 + (v1 - v0) * t)

    def image(self, name):
        img = bpy.data.images.new(name, self.size, self.size)
        rgba = np.ones((self.size, self.size, 4), np.float32)
        rgba[..., :3] = np.clip(self.px, 0, 1)
        img.pixels = rgba.ravel()
        img.pack()
        return img


def hexc(h):
    h = h.lstrip('#')
    return np.array([int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)


def blend(view, colour, mask):
    m = np.clip(mask, 0, 1)[..., None]
    view[...] = view * (1 - m) + np.array(colour, np.float32) * m


def soft(d, edge):
    """1 inside (d < 0), 0 outside, over `edge`."""
    return np.clip(0.5 - d / edge, 0, 1)


def sd_ellipse(X, Y, cx, cy, rx, ry):
    return (np.sqrt(((X - cx) / rx) ** 2 + ((Y - cy) / ry) ** 2) - 1) * min(rx, ry)


def sd_segment(X, Y, ax, ay, bx, by):
    px, py, dx, dy = X - ax, Y - ay, bx - ax, by - ay
    h = np.clip((px * dx + py * dy) / (dx * dx + dy * dy + 1e-12), 0, 1)
    return np.sqrt((px - dx * h) ** 2 + (py - dy * h) ** 2), h


def stroke(view, X, Y, points, width, colour, edge=0.0006, strength=1.0, taper=True):
    """A line through `points`; with `taper` it thins toward both ends."""
    n = len(points) - 1
    for i in range(n):
        (ax, ay), (bx, by) = points[i], points[i + 1]
        d, h = sd_segment(X, Y, ax, ay, bx, by)
        if taper:
            u = (i + h) / n
            wd = width * (0.35 + 0.65 * np.sin(np.pi * np.clip(u, 0, 1)) ** 0.7)
        else:
            wd = width
        blend(view, colour, soft(d - wd / 2, edge) * strength)


def noise(shape, seed, scale):
    """Smooth value noise, 0 to 1."""
    rng = np.random.default_rng(seed)
    h, w = shape
    gh, gw = max(2, int(h / scale) + 2), max(2, int(w / scale) + 2)
    g = rng.random((gh, gw))
    y = np.linspace(0, gh - 1.001, h)
    x = np.linspace(0, gw - 1.001, w)
    y0, x0 = y.astype(int), x.astype(int)
    fy, fx = (y - y0)[:, None], (x - x0)[None, :]
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    a = g[y0][:, x0]
    b = g[y0][:, x0 + 1]
    c = g[y0 + 1][:, x0]
    d = g[y0 + 1][:, x0 + 1]
    return a * (1 - fx) * (1 - fy) + b * fx * (1 - fy) + c * (1 - fx) * fy + d * fx * fy


def paint_face(atlas, rect, span, f):
    """Paints a face. The rect covers `span` metres, centred on the head.

    f: skin, shade, blush, lip, lip_dark, iris, iris_dark, lash, brow, lid (or None),
    and the landmarks eye (x, y, half width, half height), brow_y, nose_y, mouth_y,
    mouth_w, slant (how much the eye's outer corner lifts).
    """
    view, S, T = atlas.grid(rect)
    X = (S - 0.5) * span
    Y = (T - 0.5) * span
    skin = hexc(f["skin"])
    view[...] = skin
    shade = hexc(f["shade"])
    ex, ey, ew, eh = f["eye"]
    # Soft modelling: the eye sockets, under the nose and lip. The picture is
    # laid flat on the head, so on the sides of the head it smears into bands:
    # `mid` fades every shading mark out before the face turns to the side.
    mid = np.clip((0.074 - np.abs(X)) / 0.022, 0, 1)
    mid = mid * mid * (3 - 2 * mid)
    blend(view, shade, np.clip((np.abs(X) - 0.06) / 0.05, 0, 1) * 0.3)
    for sx in (-1, 1):
        blend(view, shade, soft(sd_ellipse(X, Y, sx * ex, ey + 0.004, ew * 1.3, eh * 2.4), 0.02) * 0.3 * mid)
        blend(view, hexc(f["blush"]), soft(sd_ellipse(X, Y, sx * 0.043, f["nose_y"] - 0.004, 0.016, 0.014), 0.024) * 0.26 * mid)
        # The side of the nose.
        blend(view, shade, soft(sd_ellipse(X, Y, sx * 0.014, (ey + f["nose_y"]) / 2, 0.006, 0.03), 0.014) * 0.14)
    light = np.clip(skin * 1.12 + 0.03, 0, 1)
    blend(view, light, soft(sd_ellipse(X, Y, 0, (ey + f["nose_y"]) / 2 + 0.004, 0.006, 0.034), 0.008) * 0.5)
    blend(view, light, soft(sd_ellipse(X, Y, 0, f["brow_y"] + 0.03, 0.04, 0.02), 0.03) * 0.25 * mid)
    blend(view, shade, soft(sd_ellipse(X, Y, 0, f["nose_y"] - 0.011, 0.013, 0.003), 0.008) * 0.22)
    for sx in (-1, 1):
        blend(view, hexc(f["lip_dark"]), soft(sd_ellipse(X, Y, sx * 0.0085, f["nose_y"] - 0.006, 0.003, 0.0015), 0.003) * 0.35)
    blend(view, shade, soft(sd_ellipse(X, Y, 0, f["mouth_y"] - 0.02, 0.014, 0.004), 0.012) * 0.14)

    for sx in (-1, 1):
        cx = sx * ex
        if f.get("upper"):
            _modelled_eye(view, X, Y, f, sx, mid)
            continue
        # Eye space: u runs from the inner corner (-1) to the outer (1).
        u = (X - cx) * sx / ew
        yy = Y - ey - f["slant"] * u * eh
        upper = eh * (1 - u * u) ** 0.5 if False else eh * np.sqrt(np.clip(1 - u * u, 0, 1)) * (1.0 - 0.12 * u)
        lower = -eh * 0.62 * np.sqrt(np.clip(1 - u * u, 0, 1)) * (1.0 + 0.1 * u)
        inside = np.minimum(upper - yy, yy - lower)
        inside = np.where(np.abs(u) < 1, inside, -1)
        m = soft(-inside, 0.0012)
        if f.get("lid"):
            lid = soft(sd_ellipse(X, Y, cx + sx * 0.002, ey + eh * 1.5, ew * 1.12, eh * 1.6), 0.008)
            blend(view, hexc(f["lid"]), lid * 0.75 * mid)
            if f.get("sweep"):
                # The shadow sweeps out and up from the eye toward the temple.
                far = np.clip((0.086 - np.abs(X)) / 0.02, 0, 1)
                d, h = sd_segment(X, Y, cx + sx * ew * 0.3, ey + eh * 1.3, cx + sx * ew * 2.3, ey + eh * 2.6)
                blend(view, hexc(f["lid"]), soft(d - eh * (1.5 - 0.6 * h), 0.009) * f["sweep"] * far)
        white = np.array([0.93, 0.93, 0.95], np.float32)
        blend(view, white, m)
        blend(view, [0.62, 0.62, 0.7], m * np.clip((yy - upper * 0.35) / (eh * 0.7), 0, 1) * 0.8)
        # Iris, pupil and a highlight.
        gx, gy = f.get("gaze", (0.0, 0.0))
        ix, iy, ir = cx - sx * ew * 0.06 + gx * ew, ey + eh * 0.1 + gy * eh, eh * 0.98
        r = np.sqrt((X - ix) ** 2 + (Y - iy) ** 2)
        blend(view, hexc(f["iris_dark"]), m * soft(r - ir, 0.001))
        blend(view, hexc(f["iris"]), m * soft(r - ir * 0.86, 0.0015) * np.clip(0.55 + (iy - Y) / ir * 0.6, 0.15, 1))
        # Fine rays in the iris, a pale ring round the pupil and a dark rim.
        ang = np.arctan2(Y - iy, X - ix)
        rays = 0.5 + 0.5 * np.sin(ang * 23 + 2.0 * np.sin(ang * 7))
        in_iris = m * soft(r - ir * 0.84, 0.0012)
        blend(view, np.clip(hexc(f["iris"]) * 1.35 + 0.08, 0, 1), in_iris * rays * np.clip((r / ir - 0.4) / 0.3, 0, 1) * 0.45)
        blend(view, np.clip(hexc(f["iris"]) * 1.5 + 0.15, 0, 1), in_iris * soft(np.abs(r - ir * 0.5) - ir * 0.06, 0.001) * 0.5 * np.clip(0.4 + (iy - Y) / ir, 0, 1))
        blend(view, hexc(f["iris_dark"]) * 0.6, m * soft(np.abs(r - ir * 0.93) - ir * 0.07, 0.0008) * 0.85)
        blend(view, [0.02, 0.02, 0.04], m * soft(r - ir * 0.4, 0.001))
        # The lid's shadow across the top of the eye, then two highlights.
        blend(view, [0.05, 0.05, 0.1], m * np.clip((yy - upper * 0.45) / (eh * 0.55), 0, 1) * 0.45)
        hx, hy = ix - 0.0028, iy + ir * 0.42
        blend(view, [1, 1, 1], m * soft(np.sqrt((X - hx) ** 2 + (Y - hy) ** 2) - ir * 0.21, 0.0008))
        blend(view, [1, 1, 1], m * soft(np.sqrt((X - ix - 0.0026) ** 2 + (Y - iy + ir * 0.45) ** 2) - ir * 0.1, 0.0008) * 0.8)
        # The pink inner corner.
        blend(view, hexc(f["blush"]), m * np.clip((-u - 0.78) / 0.2, 0, 1) * 0.7)
        # Upper lash: thick, with a flick at the outer corner; then the lower line.
        us = np.linspace(-1, 1.07, 24)
        pts = [(cx + sx * ew * a, ey + f["slant"] * a * eh + eh * math.sqrt(max(0.0, 1 - min(a, 1) ** 2)) * (1.0 - 0.12 * a) + (0.0 if a <= 1 else (a - 1) * eh * 1.2)) for a in us]
        stroke(view, X, Y, pts, eh * 0.34, hexc(f["lash"]), taper=False)
        # Single lashes that fan out from the outer half of the lid.
        for a in np.linspace(0.05, 1.0, 7):
            bx = cx + sx * ew * a
            by0 = ey + f["slant"] * a * eh + eh * math.sqrt(max(0.0, 1 - a * a)) * (1.0 - 0.12 * a)
            long = eh * (0.35 + 0.5 * a)
            stroke(view, X, Y, [(bx, by0), (bx + sx * long * (0.25 + 0.7 * a), by0 + long * 0.8)], eh * 0.12, hexc(f["lash"]), strength=0.9)
        us = np.linspace(-0.85, 1, 16)
        pts = [(cx + sx * ew * a, ey + f["slant"] * a * eh - eh * 0.62 * math.sqrt(max(0.0, 1 - a * a)) * (1.0 + 0.1 * a)) for a in us]
        stroke(view, X, Y, pts, eh * 0.1, hexc(f["lash"]), strength=0.55, taper=False)
        # The crease above the lid.
        us = np.linspace(-0.8, 0.95, 14)
        pts = [(cx + sx * ew * a, ey + f["slant"] * a * eh + eh * 1.45 * math.sqrt(max(0.0, 1 - a * a * 0.8))) for a in us]
        stroke(view, X, Y, pts, 0.0011, shade * 0.75, strength=0.6)
        # Brow.
        by = f["brow_y"]
        pts = [(cx + sx * ew * a, by + 0.006 * (1 - (a - 0.15) ** 2) + f.get("brow_lift", 0.0) * a) for a in np.linspace(-1.1, 1.25, 12)]
        stroke(view, X, Y, pts, f.get("brow_w", 0.0042), hexc(f["brow"]), edge=0.0016, strength=0.8)
        for (bx, byy) in pts[1:-1:1]:
            for dx in (0.0, 0.0018):
                stroke(view, X, Y, [(bx + sx * dx, byy - 0.0016), (bx + sx * (dx + 0.0032), byy + 0.0022)], 0.0007, hexc(f["brow"]) * 0.6, strength=0.75)

    # Lips: a bowed upper lip, a fuller lower lip and the line between.
    my, mw = f["mouth_y"], f["mouth_w"]
    u = X / mw
    inm = np.abs(u) < 1
    arch = np.sqrt(np.clip(1 - u * u, 0, 1))
    top = my + 0.0065 * arch * (1 - 0.35 * np.exp(-(u / 0.22) ** 2)) + 0.001
    line = my - 0.0012 * (1 - arch) * 0 + 0.0008 * np.cos(u * math.pi) * 0
    bottom = my - 0.0085 * arch ** 0.8
    lip = hexc(f["lip"])
    up = np.where(inm, np.minimum(top - Y, Y - line), -1)
    lo = np.where(inm, np.minimum(line - Y, Y - bottom), -1)
    blend(view, lip * 0.86, soft(-up, 0.0012))
    blend(view, lip, soft(-lo, 0.0012))
    # The lips darken toward the corners and the lower lip pales toward its edge.
    blend(view, hexc(f["lip_dark"]), soft(-np.maximum(up, lo), 0.0012) * np.clip((np.abs(u) - 0.45) / 0.55, 0, 1) * 0.55)
    blend(view, np.clip(lip * 1.12 + 0.05, 0, 1), soft(-lo, 0.0012) * np.clip((line - Y) / 0.006 - 0.5, 0, 1) * 0.5 * (1 - np.abs(u)))
    for k in np.linspace(-0.55, 0.55, 7):
        d, _ = sd_segment(X, Y, k * mw, my - 0.001, k * mw * 1.08, my - 0.0075 * math.sqrt(1 - k * k))
        blend(view, lip * 0.8, soft(d - 0.0003, 0.0006) * 0.3)
    blend(view, np.clip(lip * 1.25 + 0.12, 0, 1), soft(sd_ellipse(X, Y, 0, my - 0.0042, mw * 0.4, 0.0018), 0.002) * 0.55)
    stroke(view, X, Y, [(-mw * 1.04, my + 0.0006), (-mw * 0.5, my - 0.0004), (0, my - 0.0002), (mw * 0.5, my - 0.0004), (mw * 1.04, my + 0.0006)], 0.0016, hexc(f["lip_dark"]), strength=0.9)


def _modelled_eye(view, X, Y, f, sx, mid):
    """The paint round an eye opening that the head models: shadow, lash lines, crease, brow.
    f["upper"] and f["lower"] are the lid edges of the right eye, inner corner first."""
    ex, ey, ew, eh = f["eye"]
    cx = sx * ex
    shade = hexc(f["shade"])
    up = [(sx * x, y) for x, y in f["upper"]]
    lo = [(sx * x, y) for x, y in f["lower"]]
    if f.get("lid"):
        lid = soft(sd_ellipse(X, Y, cx + sx * 0.002, ey + eh * 1.3, ew * 1.15, eh * 1.9), 0.008)
        blend(view, hexc(f["lid"]), lid * 0.75 * mid)
        if f.get("sweep"):
            far = np.clip((0.086 - np.abs(X)) / 0.02, 0, 1)
            d, h = sd_segment(X, Y, cx + sx * ew * 0.3, ey + eh * 1.3, cx + sx * ew * 2.3, ey + eh * 2.6)
            blend(view, hexc(f["lid"]), soft(d - eh * (1.5 - 0.6 * h), 0.009) * f["sweep"] * far)
    else:
        blend(view, shade, soft(sd_ellipse(X, Y, cx, ey + eh * 1.2, ew * 1.1, eh * 1.6), 0.008) * 0.3 * mid)
    lash = hexc(f["lash"])
    # The upper lash line, with a flick past the outer corner, and single lashes.
    (ax, ay), (bx, by) = up[-2], up[-1]
    flick = (bx + (bx - ax) * 0.5 + sx * ew * 0.1, by + eh * 0.45)
    stroke(view, X, Y, up + [flick], eh * 0.42, lash, taper=False)
    n = len(up)
    for i in range(n // 2, n):
        px, py = up[i]
        a = (i - n // 2 + 1) / (n - n // 2)
        long = eh * (0.4 + 0.5 * a)
        stroke(view, X, Y, [(px, py), (px + sx * long * (0.3 + 0.6 * a), py + long * 0.85)], eh * 0.13, lash, strength=0.9)
    stroke(view, X, Y, lo, eh * 0.16, lash, strength=0.6, taper=False)
    # The crease above the lid.
    stroke(view, X, Y, [(x, y + eh * 0.85 * math.sin(math.pi * (i + 0.5) / n)) for i, (x, y) in enumerate(up)], 0.0011, shade * 0.75, strength=0.55)
    by = f["brow_y"]
    pts = [(cx + sx * ew * a, by + 0.006 * (1 - (a - 0.15) ** 2) + f.get("brow_lift", 0.0) * a) for a in np.linspace(-1.1, 1.25, 12)]
    stroke(view, X, Y, pts, f.get("brow_w", 0.0042), hexc(f["brow"]), edge=0.0016, strength=0.8)
    for (bx, byy) in pts[1:-1]:
        for dx in (0.0, 0.0018):
            stroke(view, X, Y, [(bx + sx * dx, byy - 0.0016), (bx + sx * (dx + 0.0032), byy + 0.0022)], 0.0007, hexc(f["brow"]) * 0.6, strength=0.75)


def paint_eye(atlas, rect, f, size=0.4):
    """An eyeball seen from the front: the rect spans its width. `size` is the iris's
    radius as a part of the eyeball's half width."""
    view, S, T = atlas.grid(rect)
    X, Y = (S - 0.5) * 2, (T - 0.5) * 2
    view[...] = (0.93, 0.93, 0.95)
    rr = np.sqrt(X ** 2 + Y ** 2)
    blend(view, hexc(f["blush"]), np.clip((rr - 0.55) / 0.5, 0, 1) * 0.35)
    gx, gy = f.get("gaze", (0.0, 0.0))
    ix, iy, ir = gx * size, gy * size, size
    r = np.sqrt((X - ix) ** 2 + (Y - iy) ** 2)
    e = 0.012
    blend(view, hexc(f["iris_dark"]), soft(r - ir, e))
    blend(view, hexc(f["iris"]), soft(r - ir * 0.86, e) * np.clip(0.55 + (iy - Y) / ir * 0.6, 0.15, 1))
    ang = np.arctan2(Y - iy, X - ix)
    rays = 0.5 + 0.5 * np.sin(ang * 23 + 2.0 * np.sin(ang * 7))
    inside = soft(r - ir * 0.84, e)
    blend(view, np.clip(hexc(f["iris"]) * 1.35 + 0.08, 0, 1), inside * rays * np.clip((r / ir - 0.4) / 0.3, 0, 1) * 0.45)
    blend(view, np.clip(hexc(f["iris"]) * 1.5 + 0.15, 0, 1), inside * soft(np.abs(r - ir * 0.5) - ir * 0.06, e) * 0.5 * np.clip(0.4 + (iy - Y) / ir, 0, 1))
    blend(view, hexc(f["iris_dark"]) * 0.6, soft(np.abs(r - ir * 0.93) - ir * 0.07, e) * 0.85)
    blend(view, [0.02, 0.02, 0.04], soft(r - ir * 0.4, e))
    # The lid's shadow over the top of the eye, then two highlights.
    blend(view, [0.05, 0.05, 0.1], np.clip((Y - iy - ir * 0.25) / (ir * 1.2), 0, 1) * 0.5)
    blend(view, [1, 1, 1], soft(np.sqrt((X - ix + ir * 0.33) ** 2 + (Y - iy - ir * 0.38) ** 2) - ir * 0.2, e))
    blend(view, [1, 1, 1], soft(np.sqrt((X - ix - ir * 0.3) ** 2 + (Y - iy + ir * 0.42) ** 2) - ir * 0.09, e) * 0.8)


def paint_hair(atlas, rect, base, light, dark, seed=1, bands=None, band_colour=None):
    """Strands that run along t. `bands` is a list of (t, half height) rings across them."""
    view, S, T = atlas.grid(rect)
    h, w = S.shape
    rng = np.random.default_rng(seed)
    col = np.zeros(w)
    for width, amp in ((2, 0.5), (5, 0.3), (17, 0.2)):
        r = rng.random(w // width + 2)
        col += amp * np.repeat(r, width)[:w]
    col = (col - col.min()) / (col.max() - col.min())
    k = col[None, :] * np.ones((h, 1))
    view[...] = hexc(base)
    blend(view, hexc(light), np.clip(k - 0.55, 0, 1) * 1.8)
    blend(view, hexc(dark), np.clip(0.45 - k, 0, 1) * 1.8)
    if bands:
        for t, half in bands:
            d = np.abs(T - t) - half
            c = hexc(band_colour)
            blend(view, c, soft(d, 0.004))
            blend(view, np.clip(c * 1.3 + 0.1, 0, 1), soft(np.abs(T - t - half * 0.3) - half * 0.2, 0.004) * 0.7)
            blend(view, c * 0.55, soft(np.abs(d) - 0.004, 0.004) * 0.8)


# ---------------------------------------------------------------- rig
class Rig:
    def __init__(self):
        self.bones = []  # name, head, tail, parent, radius, side

    def bone(self, name, head, tail, parent=None, radius=0.1, side=0):
        self.bones.append((name, np.array(head, float), np.array(tail, float), parent, radius, side))

    def get(self, name):
        return next(b for b in self.bones if b[0] == name)

    def turn(self, names, pivot, axis, degrees):
        m = np.array(Quaternion(Vector(axis), math.radians(degrees)).to_matrix())
        pivot = np.array(pivot, float)
        self.bones = [(n, (h - pivot) @ m.T + pivot, (t - pivot) @ m.T + pivot, p, r, s) if n in names else (n, h, t, p, r, s) for (n, h, t, p, r, s) in self.bones]

    def build(self):
        arm = bpy.data.armatures.new("rig")
        ao = bpy.data.objects.new("rig", arm)
        bpy.context.collection.objects.link(ao)
        bpy.context.view_layer.objects.active = ao
        bpy.ops.object.mode_set(mode='EDIT')
        for name, head, tail, parent, _, _ in self.bones:
            b = arm.edit_bones.new(name)
            b.head, b.tail = B(head), B(tail)
            if parent:
                b.parent = arm.edit_bones[parent]
        bpy.ops.object.mode_set(mode='OBJECT')
        return ao

    def weights(self, co, names, power=4.0):
        """Weights by distance to each named bone, over the bone's radius."""
        out = np.zeros((len(co), len(names)))
        for k, name in enumerate(names):
            _, head, tail, _, radius, side = self.get(name)
            d = tail - head
            h = np.clip(((co - head) @ d) / (d @ d), 0, 1)
            dist = np.linalg.norm(co - (head + h[:, None] * d), axis=1)
            w = 1.0 / (dist / radius + 0.08) ** power
            if side:
                w = w * np.clip(0.5 + side * co[:, 0] / 0.02, 0, 1)
            out[:, k] = w
        # Keep the three strongest.
        if len(names) > 3:
            cut = np.sort(out, axis=1)[:, -3][:, None]
            out = np.where(out >= cut, out, 0)
        return out / out.sum(axis=1, keepdims=True)


def bind(ob, names, w):
    for k, name in enumerate(names):
        g = ob.vertex_groups.get(name) or ob.vertex_groups.new(name=name)
        for i in np.nonzero(w[:, k] > 0.003)[0]:
            g.add([int(i)], float(w[i, k]), 'REPLACE')


PANELS = 8


def skirt_bones(rig, top, mid, hem, radii, parent="hips"):
    """Two bones for each of the PANELS strips of a skirt, so it can swing and flare.
    radii: the skirt's radius at the top, the middle and the hem."""
    for i in range(PANELS):
        a = 2 * math.pi * i / PANELS
        o = np.array((math.sin(a), 0.0, math.cos(a)))
        p0, p1, p2 = o * radii[0] + (0, top, 0), o * radii[1] + (0, mid, 0), o * radii[2] + (0, hem, 0)
        rig.bone(f"skirt-{i}", p0, p1, parent, 0.1)
        rig.bone(f"skirt-{i}-b", p1, p2, f"skirt-{i}", 0.1)


def skirt_weights(co, top, mid, soft=0.14):
    """(names, weights) for a skirt's vertices: column 0 is what is left for the
    waist, then each strip's upper and lower bone. A vertex follows its two nearest
    strips, the upper bones below `top` and the lower ones below `mid`."""
    names = ["waist"] + [n for i in range(PANELS) for n in (f"skirt-{i}", f"skirt-{i}-b")]
    w = np.zeros((len(co), len(names)))
    def ease(x):
        x = np.clip(x, 0, 1)
        return x * x * (3 - 2 * x)
    k1 = ease((top - co[:, 1]) / soft)
    k2 = ease((mid + soft / 2 - co[:, 1]) / soft)
    ang = np.arctan2(co[:, 0], co[:, 2])
    step = 2 * math.pi / PANELS
    w[:, 0] = 1 - k1
    for i in range(PANELS):
        d = np.abs((ang - i * step + math.pi) % (2 * math.pi) - math.pi)
        near = ease(1 - d / step)
        w[:, 1 + 2 * i] = near * k1 * (1 - k2)
        w[:, 2 + 2 * i] = near * k1 * k2
    return names, w / w.sum(axis=1, keepdims=True)


def rigid(ob, name):
    g = ob.vertex_groups.new(name=name)
    g.add(list(range(len(ob.data.vertices))), 1.0, 'REPLACE')


def material(name, image, rough=0.75):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = rough
    tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    mat.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    return mat


def finish(name, objects, armature, mat, out, limit=None):
    """Joins the parts, binds them to the armature and writes the .glb.
    More than `limit` triangles is an error: the model keeps to its budget."""
    # Triangles for each part, largest first: the budget is kept part by part.
    for n, t in sorted(((ob.name, sum(len(p.vertices) - 2 for p in ob.data.polygons)) for ob in objects), key=lambda r: -r[1]):
        print(f"  part {n:16} {t:6}")
    for ob in objects:
        ob.data.materials.clear()
        ob.data.materials.append(mat)
        if "st" in ob.data.attributes:
            ob.data.attributes.remove(ob.data.attributes["st"])
    with bpy.context.temp_override(active_object=objects[0], object=objects[0], selected_objects=objects, selected_editable_objects=objects):
        bpy.ops.object.join()
    ob = objects[0]
    ob.name = name
    uv = ob.data.uv_layers["UVMap"]
    ob.data.uv_layers.active = uv
    uv.active_render = True
    ob.parent = armature
    m = ob.modifiers.new("arm", 'ARMATURE')
    m.object = armature
    ob.data.validate()
    count = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    print(name, "triangles:", count)
    if limit and count > limit:
        raise SystemExit(f"{name} has {count} triangles; its budget is {limit}")
    bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', use_active_scene=True, export_animations=False, export_skins=True, export_yup=True, export_image_format='AUTO')
    return ob


def pose(armature, turns=None, scales=None):
    """Poses bones for a preview: turns are (axis, degrees) in the game's axes."""
    for b in armature.pose.bones:
        b.rotation_mode = 'QUATERNION'
        b.rotation_quaternion = (1, 0, 0, 0)
        b.scale = (1, 1, 1)
    bpy.context.view_layer.update()
    for name, (axis, degrees) in (turns or {}).items():
        b = armature.pose.bones[name]
        q = Quaternion(B(axis), math.radians(degrees))
        g = b.matrix.to_quaternion()
        b.rotation_quaternion = b.rotation_quaternion @ (g.inverted() @ q @ g)
        bpy.context.view_layer.update()
    for name, k in (scales or {}).items():
        armature.pose.bones[name].scale = (k, k, k)
    bpy.context.view_layer.update()


def preview(path, eye, aim, lens=50, size=(900, 900)):
    """Renders a still for a look at the model (eye and aim in game axes)."""
    sc = bpy.context.scene
    cam = bpy.data.cameras.new("cam")
    cam.lens = lens
    co = bpy.data.objects.new("cam", cam)
    sc.collection.objects.link(co)
    co.location = B(eye)
    d = B(aim) - B(eye)
    co.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()
    sc.camera = co
    sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'STUDIO'
    sc.display.shading.color_type = 'TEXTURE'
    sc.render.resolution_x, sc.render.resolution_y = size
    sc.render.filepath = path
    sc.render.film_transparent = False
    if sc.world is None:
        sc.world = bpy.data.worlds.new("w")
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(co)
