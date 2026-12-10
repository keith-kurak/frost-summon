import bpy, bmesh, sys, numpy as np
from mathutils import Vector
out = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
# a 1 m column along Z, two bones
bm = bmesh.new()
bmesh.ops.create_cone(bm, segments=12, radius1=0.1, radius2=0.1, depth=1.0, cap_ends=True)
for v in bm.verts: v.co.z += 0.5
bmesh.ops.bisect_plane(bm, geom=bm.verts[:]+bm.edges[:]+bm.faces[:], plane_co=(0,0,0.5), plane_no=(0,0,1))
uv = bm.loops.layers.uv.new("UVMap")
for f in bm.faces:
    for l in f.loops: l[uv].uv = (0.5, l.vert.co.z)
me = bpy.data.meshes.new("spike"); bm.to_mesh(me)
ob = bpy.data.objects.new("spike", me); bpy.context.collection.objects.link(ob)
arm = bpy.data.armatures.new("rig"); ao = bpy.data.objects.new("rig", arm); bpy.context.collection.objects.link(ao)
bpy.context.view_layer.objects.active = ao; bpy.ops.object.mode_set(mode='EDIT')
a = arm.edit_bones.new("lower"); a.head = (0,0,0); a.tail = (0,0,0.5)
b = arm.edit_bones.new("upper"); b.head = (0,0,0.5); b.tail = (0,0,1.0); b.parent = a
bpy.ops.object.mode_set(mode='OBJECT')
ga = ob.vertex_groups.new(name="lower"); gb = ob.vertex_groups.new(name="upper")
for v in me.vertices:
    k = min(1, max(0, (v.co.z - 0.3) / 0.4)); ga.add([v.index], 1-k, 'REPLACE'); gb.add([v.index], k, 'REPLACE')
ob.parent = ao; m = ob.modifiers.new("arm", 'ARMATURE'); m.object = ao
img = bpy.data.images.new("spiketex", 64, 64); px = np.zeros((64,64,4), np.float32); px[...,3] = 1
px[:32,:,0] = 1; px[32:,:,2] = 1; img.pixels = px.ravel(); img.filepath_raw = "/tmp/_spike.png"; img.file_format = 'PNG'; img.pack()
mat = bpy.data.materials.new("skin"); mat.use_nodes = True; mat.use_backface_culling = True
bsdf = mat.node_tree.nodes["Principled BSDF"]; tex = mat.node_tree.nodes.new("ShaderNodeTexImage"); tex.image = img
mat.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"]); me.materials.append(mat)
bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', use_active_scene=True, export_animations=False, export_skins=True, export_yup=True)
