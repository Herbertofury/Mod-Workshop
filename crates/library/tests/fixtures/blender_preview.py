# Synthetic factory scene to compare native readers with actual vendor writers.
import bpy
from pathlib import Path
folder=Path(__file__).resolve().parent
assert folder.parent.name=="target" and folder.name.startswith("mw-preview-check-")
cube=bpy.data.objects["Cube"]
print('fixture',len(cube.data.vertices),len(cube.data.polygons),len(cube.data.loop_triangles))
for name,operator in [
    ('box.obj',bpy.ops.wm.obj_export),
    ('box.ply',bpy.ops.wm.ply_export),
    ('box.stl',bpy.ops.wm.stl_export),
    ('box.usdc',bpy.ops.wm.usd_export),
    ('box.fbx',bpy.ops.export_scene.fbx),
]:
    output=folder/name
    if output.exists(): continue
    try: print(name,operator(filepath=str(output), check_existing=False))
    except Exception as error: print('ERROR',name,error)
for name,compress in [('box.blend',False),('compressed.blend',True)]:
    if not (folder/name).exists():
        bpy.ops.wm.save_as_mainfile(filepath=str(folder/name),compress=compress,check_existing=False,copy=True,relative_remap=False)

# Compare an animated, textured two-joint model in both glTF bundle representations.
out=folder
assert not (out/'artist.glb').exists() and not (out/'artist.gltf').exists()
mesh=bpy.data.objects['Cube']
for obj in list(bpy.context.selected_objects):
    obj.select_set(False)
bpy.ops.object.armature_add(enter_editmode=True)
rig=bpy.context.object
root=rig.data.edit_bones[0]
root.name="Base"
root.head=(0,0,-1)
root.tail=(0,0,0)
upper=rig.data.edit_bones.new("Pivot")
upper.head=root.tail
upper.tail=(0,0,1)
upper.parent=root
upper.use_connect=True
bpy.ops.object.mode_set(mode='POSE')
bone=rig.pose.bones["Pivot"]
bone.rotation_mode='XYZ'
for frame,a in [(1,0.),(13,0.8),(25,0.)]:
    bone.rotation_euler[2]=a
    bone.keyframe_insert(data_path="rotation_euler",frame=frame)
bpy.ops.object.mode_set(mode='OBJECT')
for name,top in [("Base",False),("Pivot",True)]:
    group=mesh.vertex_groups.new(name=name)
    group.add([v.index for v in mesh.data.vertices if (v.co.z>0)==top],1.,'REPLACE')
modifier=mesh.modifiers.new(name='Articulated',type='ARMATURE')
modifier.object=rig
mesh.parent=rig
mat=mesh.active_material
mat.name="Copper textile"
texture=bpy.data.images.new("Pattern",width=32,height=32)
texture.pixels=[p for y in range(32) for x in range(32) for p in ((0.95,0.18,0.22,1.) if ((x//4+y//4)%2) else (0.12,0.76,0.78,1.))]
texture.pack()
shader=mat.node_tree.nodes.get("Principled BSDF")
shader.inputs["Roughness"].default_value=0.33
shader.inputs["Metallic"].default_value=0.47
n=mat.node_tree.nodes.new(type='ShaderNodeTexImage')
n.image=texture
mat.node_tree.links.new(n.outputs[0],shader.inputs["Base Color"])
mesh.select_set(True)
rig.select_set(True)
bpy.context.scene.frame_start=1
bpy.context.scene.frame_end=25
bpy.context.scene.frame_set(1)
for name,fmt in [('artist.glb','GLB'),('artist.gltf','GLTF_SEPARATE')]:
    print(name,bpy.ops.export_scene.gltf(filepath=str(out/name),export_format=fmt,export_animations=True,export_frame_range=True,use_selection=True,check_existing=False))
