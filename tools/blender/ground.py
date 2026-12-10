"""The field's floor: a grid of tiles that share one texture which repeats without a seam.

Blender -b --python tools/blender/ground.py -- <out.glb>
"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from lib import reset, B, hexc, material

args = sys.argv[sys.argv.index("--") + 1:]
reset()
N, TILE, COUNT = 1024, 7.0, 36


def periodic(seed, fx, fy):
    """Noise that repeats at the edges: white noise with only low frequencies kept."""
    rng = np.random.default_rng(seed)
    f = np.fft.fft2(rng.standard_normal((N, N)))
    ky, kx = np.meshgrid(np.fft.fftfreq(N) * N, np.fft.fftfreq(N) * N, indexing="ij")
    f *= np.exp(-((kx / fx) ** 2 + (ky / fy) ** 2))
    f[0, 0] = 0
    out = np.real(np.fft.ifft2(f))
    return out / out.std()


# Long thin streaks, as wind leaves on shallow water, over slow patches and fine grain.
streak = periodic(1, 5, 70) * 0.6 + periodic(2, 14, 160) * 0.4
patch = periodic(3, 4, 5)
grain = periodic(4, 220, 220)
tone = 0.5 + 0.12 * streak + 0.1 * patch + 0.05 * grain
px = np.zeros((N, N, 3), np.float32)
px[...] = hexc("#33455c")
dark, light = hexc("#27364a"), hexc("#4a607a")
m = np.clip(tone, 0, 1)[..., None]
px[...] = dark * (1 - m) + light * m
img = bpy.data.images.new("ground", N, N)
rgba = np.ones((N, N, 4), np.float32)
rgba[..., :3] = np.clip(px, 0, 1)
img.pixels = rgba.ravel()
img.pack()

verts, faces, uvs = [], [], []
half = COUNT * TILE / 2
for j in range(COUNT):
    for i in range(COUNT):
        x, z = -half + i * TILE, -half + j * TILE
        n = len(verts)
        verts += [B((x, 0, z)), B((x + TILE, 0, z)), B((x + TILE, 0, z + TILE)), B((x, 0, z + TILE))]
        faces.append((n + 3, n + 2, n + 1, n))
        uvs += [(0, 1), (1, 1), (1, 0), (0, 0)]
me = bpy.data.meshes.new("ground")
me.from_pydata([tuple(v) for v in verts], [], faces)
uv = me.uv_layers.new(name="UVMap")
for k, l in enumerate(me.loops):
    uv.data[k].uv = uvs[k]
ob = bpy.data.objects.new("ground", me)
bpy.context.scene.collection.objects.link(ob)
me.materials.append(material("ground", img, rough=0.7))
up = sum(p.normal.z for p in me.polygons)
print("ground triangles:", len(faces) * 2, "normal up:", up > 0)
bpy.ops.export_scene.gltf(filepath=args[0], export_format='GLB', use_active_scene=True, export_animations=False, export_yup=True)
