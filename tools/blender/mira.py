"""Mira, the caller: builds art/mira.glb. Run: blender -b --python mira.py -- <out.glb> [preview dir]"""
import sys, os, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bpy
from lib import *
from parts import head_pieces, arm_pieces, mitten, skull_z
from donor import donor_body, slim_neck
from face import sculpted_head, eyeball, lid_patch, tuck_nape

args = sys.argv[sys.argv.index("--") + 1:]
reset()

# Her proportions: the head is 0.135 of her height (7.4 heads tall) and the
# waist is at 0.66 of it, as on a PS3-era heroine.
HEAD = np.array((0.0, 1.571, 0.0))
HW, HH, HD = 0.193, 0.228, 0.205
# The painted nose and mouth were placed for a head 0.25 high; they move with its size.
FACE = HH / 0.25
# The shoulder joints are the body's own sockets (see donor_body).
SH = (0.133, 1.362, 0.04)
UPPER, FORE = 0.28, 0.26
SPAN = 0.34

# ------------------------------------------------------------ head
# The head comes first: the face paint, the eyes and the lids follow its features.
head, marks = sculpted_head("head", HEAD, HW, HH, HD, eye_open=1.42, eye_wide=1.12, full=0.6, soften=1.0, nose=0.8, nose_wide=0.85, lips=1.8, smooth=3)
tuck_nape(head)

# ------------------------------------------------------------ texture
at = Atlas(2048)
at.rect("face", 0, 0.5, 0.5, 1)
at.rect("front", 0.5, 0.5, 0.75, 1)
at.rect("back", 0.75, 0.5, 1, 1)
at.rect("skirt", 0, 0, 0.5, 0.5)
at.rect("sleeve", 0.5, 0.25, 0.75, 0.5)
at.rect("sash", 0.75, 0.375, 1, 0.5)
at.rect("eye", 0.75, 0.25, 0.875, 0.375)
at.rect("hair", 0.5, 0, 0.75, 0.25)
for i, n in enumerate(("skin", "gold", "lid", "ribbon")):
    at.rect(n, 0.75 + 0.125 * (i % 2), 0.125 * (i // 2), 0.875 + 0.125 * (i % 2), 0.125 + 0.125 * (i // 2))
SKIN = "#eecdb0"
face = dict(skin=SKIN, shade="#d6ad95", blush="#e89a8c", lip="#cc6f70", lip_dark="#7a3a3c", iris="#5a9a72", iris_dark="#1e3a2c",
            lash="#2a1a14", brow="#3a2416", lid=None, eye=(0.039, 0.011, 0.0185, 0.009), slant=0.12, brow_y=0.038, nose_y=-0.03 * FACE,
            mouth_y=-0.0715 * FACE, mouth_w=0.027 * FACE)
mx, my, mz, mhw, mhh = marks["eye"]
face.update(eye=(mx - HEAD[0], my - HEAD[1], mhw, mhh), brow_y=my - HEAD[1] + mhh + 0.017,
            upper=[(x - HEAD[0], y - HEAD[1]) for x, y in marks["upper"]], lower=[(x - HEAD[0], y - HEAD[1]) for x, y in marks["lower"]])
paint_face(at, "face", SPAN, face)
paint_eye(at, "eye", face, size=0.5)
v, S, T = at.grid("skin"); v[...] = hexc(SKIN)
v, S, T = at.grid("gold"); v[...] = hexc("#e0a020"); blend(v, hexc("#a86a10"), np.clip(0.5 - T, 0, 1) * 0.8)
v, S, T = at.grid("ribbon"); v[...] = hexc("#c8324a")
v, S, T = at.grid("lid"); v[...] = hexc(SKIN); blend(v, hexc("#c79a82"), np.clip(T - 0.5, 0, 1) * 0.5); blend(v, hexc("#2a1a14"), soft(np.abs(T - 0.3) - 0.06, 0.03))
paint_hair(at, "hair", "#3a2416", "#6a4428", "#1c0f0a", seed=3)
# The tunic, front and back. X and Y are metres on the body.
FX0, FX1, FY0, FY1 = -0.25, 0.25, 0.86, 1.5
def tunic(X, Y, front, sides=True):
    """How far inside the tunic a point of the body is, in metres. The front has a
    V neck, the back a shallow one, and the armholes leave the shoulders bare."""
    if front:
        neck = np.minimum(Y - (1.285 + 1.25 * np.abs(X)), 0.066 - np.abs(X))
    else:
        neck = np.minimum(Y - 1.395 - 0.3 * np.abs(X), 0.066 - np.abs(X))
    hole = sd_ellipse(np.abs(X), Y, 0.208, 1.4, 0.095, 0.13)
    # It ends at her sides: no cloth on the underside of the arms.
    edge = np.minimum(-neck, hole)
    return np.minimum(edge, 0.128 - np.abs(X)) if sides else edge
for name in ("front", "back"):
    v, S, T = at.grid(name)
    X, Y = FX0 + (FX1 - FX0) * S, FY0 + (FY1 - FY0) * T
    v[...] = hexc("#f4f1e8")
    blend(v, hexc("#cfc8c0"), np.clip((np.abs(X) - 0.09) / 0.1, 0, 1) * 0.6)
    blend(v, hexc("#d8d2cc"), soft(np.abs(Y - 1.21) - 0.04, 0.08) * 0.25)
    # Folds that fan up from the sash.
    for k in range(-4, 5):
        d, _ = sd_segment(X, Y, k * 0.028, 1.17, k * 0.04, 1.3)
        blend(v, hexc("#cbc4bd"), soft(d - 0.003, 0.009) * 0.3)
    if name == "front":
        # The wrap: the left side lies over the right.
        d, _ = sd_segment(X, Y, 0.0, 1.285, -0.1, 1.07)
        blend(v, hexc("#b9b2ac"), soft(d - 0.002, 0.003) * 0.7)
        blend(v, hexc("#dcd6cf"), soft(d - 0.012, 0.012) * 0.4)
    # A red edge to the neck and the armholes, with a fine gold line inside it.
    cloth = tunic(X, Y, name == "front", sides=False)
    blend(v, hexc("#c8324a"), soft(cloth - 0.013, 0.003))
    blend(v, hexc("#e0a020"), soft(np.abs(cloth - 0.016) - 0.0012, 0.0015))
# The skirt: indigo pleats with a pale hem band of diamonds.
v, S, T = at.grid("skirt")
v[...] = hexc("#3b2a6e")
pleat = 0.5 + 0.5 * np.cos(S * 2 * math.pi * 14)
blend(v, hexc("#221548"), (1 - pleat) ** 2 * 0.7 * np.clip(1.15 - T, 0, 1))
blend(v, hexc("#5a48a0"), pleat ** 6 * 0.35)
blend(v, hexc("#191036"), np.clip(T - 0.82, 0, 1) * 2.0)
band = soft(np.abs(T - 0.085) - 0.045, 0.004)
blend(v, hexc("#e9e2f4"), band)
u = (S * 56) % 1.0
dia = np.abs(u - 0.5) * 0.09 / 0.5 + np.abs(T - 0.085)
blend(v, hexc("#c8324a"), soft(dia - 0.03, 0.004) * band)
blend(v, hexc("#e0a020"), soft(np.abs(np.abs(T - 0.085) - 0.045) - 0.006, 0.003))
# The sleeve: white at the shoulder, rose, then crimson at the hem.
v, S, T = at.grid("sleeve")
v[...] = hexc("#f4f1e8")
blend(v, hexc("#f0a0b4"), np.clip((T - 0.3) / 0.35, 0, 1))
blend(v, hexc("#c8324a"), np.clip((T - 0.62) / 0.3, 0, 1))
blend(v, hexc("#e0a020"), soft(np.abs(T - 0.955) - 0.012, 0.004))
blend(v, hexc("#000000"), (0.5 - 0.5 * np.cos(S * 2 * math.pi * 6)) ** 3 * 0.12)
# The sash: gold cloth with a woven line and red cords.
v, S, T = at.grid("sash")
v[...] = hexc("#e0a020")
blend(v, hexc("#f4cf60"), (0.5 + 0.5 * np.sin(S * 2 * math.pi * 40)) * (0.5 + 0.5 * np.sin(T * 2 * math.pi * 9)) * 0.5)
blend(v, hexc("#a86a10"), soft(np.abs(T - 0.5) - 0.47, 0.03) * -1 + 1)
for t in (0.4, 0.6):
    blend(v, hexc("#c8324a"), soft(np.abs(T - t) - 0.03, 0.01))
img = at.image("mira")
mat = material("mira", img)

# ------------------------------------------------------------ rig
rig = Rig()
rig.bone("root", (0, 0, 0), (0, 0.2, 0), None, 0.3)
rig.bone("hips", (0, 0.97, 0), (0, 1.12, 0), "root", 0.17)
rig.bone("chest", (0, 1.12, 0), (0, 1.38, 0), "hips", 0.17)
rig.bone("neck", (0, 1.38, 0), (0, 1.46, 0), "chest", 0.06)
rig.bone("head", (0, 1.46, 0), (0, 1.69, 0), "neck", 0.12)
parts = []
skin_pieces = [tube([((0, 0.88, 0), 0.15, 0.1), ((0, 0.93, 0), 0.16, 0.105), ((0, 1.03, 0), 0.122, 0.085), ((0, 1.2, 0), 0.145, 0.098),
                     ((0, 1.3, -0.005), 0.16, 0.105), ((0, 1.365, 0), 0.165, 0.088), ((0, 1.405, 0), 0.075, 0.06), ((0, 1.44, 0), 0.046, 0.046), ((0, 1.5, -0.005), 0.043, 0.045)], sides=24)]
hands, sleeves = [], []
for side, sx in (("l", -1), ("r", 1)):
    S = np.array((sx * SH[0], SH[1], SH[2]))
    arm, E, W = arm_pieces(sx, S, UPPER, FORE)
    hand = mitten(sx, W)
    # The sleeve widens to a deep cuff that hangs behind the wrist.
    # It starts on the upper arm and leaves the shoulder bare.
    rings = [(S + (0, -0.095, 0), 0.05, 0.05), (S + (0, -0.1, 0), 0.058, 0.06), (S + (0, -0.13, 0.002), 0.064, 0.07), (S + (0, -0.2, 0.012), 0.072, 0.09), (S + (0, -0.28, 0.035), 0.08, 0.125), (S + (0, -0.36, 0.065), 0.084, 0.162), (S + (0, -0.44, 0.1), 0.086, 0.2), (S + (0, -0.53, 0.135), 0.088, 0.235)]
    sleeve = tube(rings, sides=16, power=2.3)
    hole = tube([(rings[-1][0] + (0, -0.002, 0), 0.07, 0.205), (rings[-1][0] + (0, 0.1, -0.03), 0.05, 0.12)], sides=16, cap=True)
    hole.st[:, 1] = 2.0
    turn = 45 * sx
    for p in arm + hand + [sleeve, hole]:
        p.turn(S, (0, 0, 1), turn)
    skin_pieces += arm
    hands.append((side, hand))
    sleeves.append((side, join([sleeve, hole])))
    # The collar: from the top of the breastbone out to the shoulder joint.
    rig.bone(f"col-{side}", (sx * 0.02, S[1] + 0.015, -0.05), S, "chest", 0.05, sx)
    rig.bone(f"sh-{side}", S, E, f"col-{side}", 0.06, sx)
    rig.bone(f"el-{side}", E, W, f"sh-{side}", 0.05, sx)
    rig.bone(f"hand-{side}", W, W - (0, 0.12, 0), f"el-{side}", 0.05, sx)
    # The sleeve below the elbow turns round the forearm on its own bone, so its deep side can hang down.
    rig.bone(f"cuff-{side}", E, W, f"el-{side}", 0.05, sx)
    rig.turn([f"sh-{side}", f"el-{side}", f"hand-{side}", f"cuff-{side}"], S, (0, 0, 1), turn)
rig.bone("tail-0", (0, 1.46, 0.11), (0, 1.25, 0.15), "head", 0.06)
rig.bone("tail-1", (0, 1.25, 0.15), (0, 1.0, 0.17), "tail-0", 0.06)
EX, EY = face["eye"][0], face["eye"][1]
for side, sx in (("l", -1), ("r", 1)):
    rig.bone(f"lid-{side}", HEAD + (sx * EX, EY, -0.07), HEAD + (sx * EX, EY, -0.12), "head", 0.02)

# ------------------------------------------------------------ body
# The skin is the donor body, moved onto this rig. The skirt hides where the legs would be.
def bone_ends(n):
    b = rig.get(n)
    return (b[1], b[2])
def body_shape(co):
    co = slim_neck(co, 1.425, 1.49, 0.042)
    """Keeps the chest slight under the tunic, and the waist inside the sash and the skirt."""
    x, y, z = co[:, 0], co[:, 1], co[:, 2]
    z = np.where((z < -0.085) & (y > 1.17) & (y < 1.4), -0.085 + (z + 0.085) * 0.5, z)
    k = np.clip((1.25 - y) / 0.1, 0, 1)
    k = k * k * (3 - 2 * k) * (np.abs(x) < 0.3)
    r = np.maximum(1.0, np.sqrt((x / 0.128) ** 2 + (z / 0.09) ** 2))
    f = 1 + (1 / r - 1) * k
    return np.stack([x * f, y, z * f], axis=1)
body = donor_body("body",
    heights={"Hips": (0.93, 1.03), "Spine": (1.03, 1.12), "Spine2": (1.12, 1.26), "Spine3": (1.26, 1.41), "Neck": (1.41, 1.44), "Neck2": (1.44, 1.5), "Head": (1.5, 1.68)},
    limbs={"upper_arm": {"L": bone_ends("sh-l"), "R": bone_ends("sh-r")}, "forearm": {"L": bone_ends("el-l"), "R": bone_ends("el-r")}},
    groups={"Hips": "hips", "Spine": ("hips", "chest", 1.07, 1.17), "Spine2": "chest", "Spine3": "chest", "breast": "chest", "shoulder": "col-{}", "Neck": "neck", "Neck2": "neck", "Head": "head",
            "upper_arm": "sh-{}", "forearm": "el-{}", "hand": "hand-{}", "thigh": "hips", "shin": "hips", "foot": "hips", "toe": "hips"},
    wide=0.9, arm=0.85, cut=("Head", "hand", "thigh", "shin", "foot", "toe"), shape=body_shape)
uv_by(body, lambda c, n, p, st: at.uv("skin", 0.5, 0.5))
# Under the tunic, and a little way out from its edge, the skin stays with the chest when an arm moves.
stays(body, ("sh-l", "sh-r", "el-l", "el-r"), "chest", lambda p: float(max(np.clip(0.2 - 0.8 * tunic(p[0], p[1], p[2] < 0) / 0.05, 0.2, 1.0), np.clip((p[1] - 1.29) / 0.05, 0, 1))))
# The tunic is cut from the skin, so it fits the body and bends with it.
shirt = shell("tunic", body, lambda p, n: min(tunic(p[0], p[1], n[2] < 0), p[1] - 1.0), lift=0.005)
uv_by(shirt, lambda c, n, p, st: at.uv("front" if n[2] < 0 else "back", (p[0] - FX0) / (FX1 - FX0), (p[1] - FY0) / (FY1 - FY0)))
parts.append(shirt)
# The skin under the tunic, and under the sash and the skirt, is never seen.
hide_under(body, lambda p, n: max(min(tunic(p[0], p[1], n[2] < 0), p[1] - 1.0), 1.02 - p[1]), margin=0.05)
parts.append(body)
for side, hand in hands:
    ob = clay(f"hand-{side}", hand, voxel=0.003, smooth=4, faces=300)
    uv_by(ob, lambda c, n, p, st: at.uv("skin", 0.5, 0.5))
    rigid(ob, f"hand-{side}")
    parts.append(ob)

# ------------------------------------------------------------ head
uv_by(head, lambda c, n, p, st: at.uv("face", 0.5 + (p[0] - HEAD[0]) / SPAN, 0.5 + (p[1] - HEAD[1]) / SPAN) if c[2] < 0.035 else at.uv("skin", 0.5, 0.5))
rigid(head, "head")
parts.append(head)
for side, sx in (("l", -1), ("r", 1)):
    ball, cen, radii = eyeball(marks, sx)
    eye = to_object(f"eye-{side}", ball)
    uv_by(eye, lambda c0, n, p, st, cen=cen, radii=radii: at.uv("eye", 0.5 + (p[0] - cen[0]) / (2 * radii[0]), 0.5 + (p[1] - cen[1]) / (2 * radii[1]), pad=0.004))
    rigid(eye, "head")
    parts.append(eye)
    lid = to_object(f"lid-{side}", lid_patch(marks, sx, cen, radii))
    uv_by(lid, lambda c0, n, p, st: at.uv("lid", st[0], st[1]))
    rigid(lid, f"lid-{side}")
    parts.append(lid)

# ------------------------------------------------------------ hair
def hp(x, y, z):
    return HEAD + (x * HW, y * HH, z * HD)
cap = [ellipsoid(hp(0, 0.07, 0.05), (0.5 * HW + 0.011, 0.43 * HH + 0.012, 0.5 * HD + 0.012), seg=28, rings=16),
       ellipsoid(hp(0, -0.12, 0.3), (0.44 * HW, 0.4 * HH, 0.26 * HD))]
cut = [ellipsoid(hp(0, -0.2, -0.62), (0.62 * HW, 0.5 * HH, 0.6 * HD), seg=28, rings=16)]
capob = clay("cap", cap, voxel=0.004, smooth=3, faces=450, cut=cut)
hair = []
def brow(x, y, out=0.004):
    return (HEAD[0] + x * HW, HEAD[1] + y * HH, skull_z(HEAD, HW, HH, HD, x * HW, y * HH) - out)
for x, drop, lean in ((-0.43, 0.2, -0.03), (-0.31, 0.17, -0.06), (-0.18, 0.15, -0.09), (-0.04, 0.14, -0.11), (0.1, 0.15, -0.09), (0.23, 0.17, -0.05), (0.35, 0.19, -0.01), (0.44, 0.22, 0.03)):
    hair.append(tube([(brow(x * 0.5, 0.49, 0.0), 0.02, 0.012), (brow(x * 0.8, 0.42), 0.026, 0.009), (brow(x * 0.95, 0.33), 0.026, 0.008), (brow(x + lean * 0.5, 0.25), 0.02, 0.007), (brow(x + lean, drop, 0.002), 0.004, 0.003)], sides=8))
for sx in (-1, 1):
    hair.append(tube([(hp(sx * 0.44, 0.34, -0.12), 0.016, 0.03), (hp(sx * 0.5, 0.05, -0.2), 0.014, 0.03), (hp(sx * 0.485, -0.25, -0.25), 0.012, 0.024), (hp(sx * 0.44, -0.46, -0.28), 0.008, 0.014), (hp(sx * 0.4, -0.58, -0.29), 0.003, 0.004)], sides=10))
tail = [((0, 1.47, 0.105), 0.03, 0.03), ((0, 1.4, 0.135), 0.042, 0.036), ((0, 1.25, 0.15), 0.046, 0.04), ((0, 1.1, 0.16), 0.036, 0.032), ((0, 0.98, 0.17), 0.008, 0.008)]
hair.append(tube(tail, sides=12))
hob = clay("hair", hair, voxel=0.003, smooth=3, faces=850)
def hair_uv(c, n, p, st):
    a = abs(math.atan2(p[0], p[2] + 0.02)) / math.pi
    return at.uv("hair", a * 0.9 + 0.05 + 0.25 * (p[1] - 1.3), (p[1] - 0.95) / 0.8)
uv_by(hob, hair_uv)
uv_by(capob, hair_uv)
rigid(capob, "head")
parts.append(capob)
co = coords(hob)
names = ["head", "tail-0", "tail-1"]
w = rig.weights(co, names, power=5)
w[co[:, 1] > 1.43] = (1, 0, 0)
bind(hob, names, w)
parts.append(hob)
ribbon = to_object("ribbon", tube([((0, 1.415, 0.132), 0.047, 0.041), ((0, 1.385, 0.137), 0.049, 0.043)], sides=14))
uv_by(ribbon, lambda c, n, p, st: at.uv("ribbon", 0.5, 0.5))
rigid(ribbon, "tail-0")
parts.append(ribbon)

# ------------------------------------------------------------ clothes
n = 13
rings = []
for k in range(n):
    t = k / (n - 1)
    y = 1.07 - 1.05 * t
    wide = 0.125 + 0.255 * t ** 1.05
    deep = 0.09 + 0.275 * t ** 1.05
    rings.append(((0, y, 0.01 * t), wide, deep))
skirt = to_object("skirt", tube(rings, sides=48, shape=lambda k, s: 1 + 0.045 * min(1, k / 3) * math.cos(2 * math.pi * 14 * s)))
uv_by(skirt, lambda c, n, p, st: at.uv("skirt", st[0], 1 - st[1], pad=0.004))
skirt_bones(rig, 1.02, 0.53, 0.03, (0.14, 0.27, 0.39))
names, w = skirt_weights(coords(skirt), 1.02, 0.53)
bind(skirt, ["hips"] + names[1:], w)
parts.append(skirt)
sash = to_object("sash", tube([((0, 1.02, 0), 0.166, 0.122), ((0, 1.045, 0), 0.158, 0.115), ((0, 1.1, 0), 0.142, 0.103), ((0, 1.155, 0), 0.147, 0.106), ((0, 1.17, 0), 0.14, 0.1)], sides=20, power=2.3))
uv_by(sash, lambda c, n, p, st: at.uv("sash", st[0], st[1], pad=0.004))
ys = coords(sash)[:, 1]
k = np.clip((ys - 1.07) / 0.12, 0, 1)
bind(sash, ["hips", "chest"], np.stack([1 - k, k], axis=1))
parts.append(sash)
bow = [ellipsoid((0, 1.11, 0.118), (0.035, 0.04, 0.03))]
for sx in (-1, 1):
    bow.append(ellipsoid((sx * 0.1, 1.13, 0.125), (0.085, 0.06, 0.028)).turn((sx * 0.02, 1.11, 0.12), (0, 0, 1), sx * 18))
    bow.append(tube([((sx * 0.02, 1.09, 0.125), 0.03, 0.012), ((sx * 0.06, 0.93, 0.15), 0.045, 0.01), ((sx * 0.08, 0.81, 0.17), 0.05, 0.008)], sides=10))
bob = clay("bow", bow, voxel=0.005, smooth=3, faces=260)
uv_by(bob, lambda c, n, p, st: at.uv("gold", 0.5, (p[1] - 0.79) / 0.42))
rigid(bob, "hips")
parts.append(bob)
for side, piece in sleeves:
    ob = to_object(f"sleeve-{side}", piece)
    uv_by(ob, lambda c, n, p, st: at.uv("skirt", 0.5, 0.02) if st[1] > 1.5 else at.uv("sleeve", st[0], st[1], pad=0.004))
    names = [f"sh-{side}", f"el-{side}"]
    bind(ob, [f"sh-{side}", f"cuff-{side}"], rig.weights(coords(ob), names, power=3))
    parts.append(ob)

arm = rig.build()
# A main character of a PS3-era game has about 9,000 triangles. The limit only
# guards against a count far above that.
ob = finish("mira", parts, arm, mat, args[0], limit=12000)
if len(args) > 1:
    d = args[1]
    hide = {"lid-l": 0.02, "lid-r": 0.02}
    pose(arm, scales=hide)
    preview(f"{d}/mira-front.png", (0, 1.1, -3.6), (0, 0.9, 0))
    preview(f"{d}/mira-face.png", (0.0, 1.56, -0.42), (0, 1.55, 0))
    preview(f"{d}/mira-side.png", (0.75, 1.6, -0.15), (0, 1.54, 0))
    preview(f"{d}/mira-three-quarter.png", (-0.3, 1.6, -0.5), (0, 1.56, 0))
    preview(f"{d}/mira-back.png", (-1.2, 1.5, 2.2), (0, 1.15, 0))
    preview(f"{d}/mira-torso.png", (0.0, 1.3, -1.25), (0, 1.25, 0))
    preview(f"{d}/mira-torso-side.png", (-1.0, 1.35, -0.75), (0, 1.25, 0))
    preview(f"{d}/mira-torso-back.png", (0.7, 1.4, 1.1), (0, 1.25, 0))
    for tag, deg in (("t", 45), ("high", 90)):
        pose(arm, turns={"sh-l": ((0, 0, 1), -deg), "sh-r": ((0, 0, 1), deg)}, scales=hide)
        preview(f"{d}/mira-{tag}-front.png", (0, 1.32, -1.7), (0, 1.28, 0))
        preview(f"{d}/mira-{tag}-back.png", (0.25, 1.42, 1.7), (0, 1.28, 0))
    pose(arm, turns={"sh-l": ((0, 0, 1), 40), "sh-r": ((1, 0, 0), 60)}, scales=hide)
    preview(f"{d}/mira-pose.png", (-1.2, 1.3, -2.6), (0, 1.1, 0))
