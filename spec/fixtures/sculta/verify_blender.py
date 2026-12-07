import bpy, json, math, sys
from pathlib import Path
src = str(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
bpy.ops.wm.read_factory_settings(use_empty=True)
assert bpy.ops.import_scene.gltf(filepath=src)=={'FINISHED'}
mesh=[o for o in bpy.context.scene.objects if o.type=='MESH']
assert len(mesh)==1, [o.type for o in bpy.context.scene.objects]
o=mesh[0]
world=[o.matrix_world @ v.co for v in o.data.vertices]
dims=[max(v[i] for v in world)-min(v[i] for v in world) for i in range(3)]
assert all(math.isclose(a,b,abs_tol=2e-6) for a,b in zip(sorted(dims),[0.012,0.17,0.31])),dims
o.data.calc_loop_triangles()
assert len(o.data.loop_triangles)>30
assert len(o.data.uv_layers)>0, 'No UVs in imported asset'
assert len(o.data.materials)==1 and o.data.materials[0].name.startswith('anodized_navy')
assert not any(a.type=='ARMATURE' for a in bpy.context.scene.objects)
assert not bpy.data.actions
print('SCULTA_ACCEPTANCE:'+json.dumps({'dimensionsMeters':[round(x,6) for x in dims],'vertices':len(o.data.vertices),'triangles':len(o.data.loop_triangles),'uvLayers':len(o.data.uv_layers),'material':o.data.materials[0].name,'blender':bpy.app.version_string,'animated':False}))
