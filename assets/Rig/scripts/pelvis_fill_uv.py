"""v7 pelvis build, step 3: one UV atlas for every fill (+ the hip ball / socket) and the Meshy proxy (headless):

    blender -b IN.blend --python pelvis_fill_uv.py -- OUT.blend PROXY.glb

All fill objects (*_Fill walls, *_Hip_Liner) and the four hip ball / socket spheres (flat grey Joint_Metal_v3
before v7) are joined in a temporary world-space copy, smart-UV-projected and packed into ONE 0..1 atlas, and the
UVs are copied back loop by loop. The joined proxy is exported as PROXY.glb for Meshy retexture with
enable_original_uv (Meshy paints in this atlas, so its maps drop straight onto the real objects). The ball / socket
material slots are switched to Pelvis_Fill.
"""

import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, PROXY = ARGS[0], ARGS[1]


def fill_objects():
    names = [o.name for o in bpy.data.objects if o.type == 'MESH' and
             o.name.endswith(('_Fill', '_Hip_Liner', '_Skin', '_Cap', '_Bezel'))]
    names += ['Left_Hip_Ball', 'Left_Hip_Socket', 'Right_Hip_Ball', 'Right_Hip_Socket']
    return [bpy.data.objects[n] for n in sorted(names)]


def main():
    pc.clear_pose()
    bpy.context.view_layer.update()
    mat = bpy.data.materials['Pelvis_Fill']
    objs = fill_objects()
    for o in objs:
        if not o.data.uv_layers:
            o.data.uv_layers.new(name='UVMap')
        if o.name.endswith(('_Ball', '_Socket')):
            for i in range(len(o.data.materials)):
                o.data.materials[i] = mat
    # temp joined copy in world space, built in list order (loop order = concatenation of the objects' loops)
    import bmesh
    bm = bmesh.new()
    for o in objs:
        me = o.data.copy()
        while len(me.uv_layers) > 1:
            me.uv_layers.remove(me.uv_layers[-1])
        me.uv_layers[0].name = 'UVMap'
        me.transform(o.matrix_world)
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
    jme = bpy.data.meshes.new('_fill_proxy')
    bm.to_mesh(jme)
    bm.free()
    joined = bpy.data.objects.new('_fill_proxy', jme)
    bpy.context.scene.collection.objects.link(joined)
    bpy.ops.object.select_all(action='DESELECT')
    joined.select_set(True)
    bpy.context.view_layer.objects.active = joined
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=0.004, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.004, rotate=True)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv = np.empty(len(joined.data.loops) * 2)
    joined.data.uv_layers[0].data.foreach_get('uv', uv)
    uv = uv.reshape(-1, 2)
    off = 0
    for o in objs:
        n = len(o.data.loops)
        lay = o.data.uv_layers.active
        lay.data.foreach_set('uv', uv[off:off + n].ravel())
        off += n
    assert off == len(uv), (off, len(uv))
    # proxy export (joined, world space, one material)
    joined.data.materials.clear()
    joined.data.materials.append(mat)
    bpy.ops.object.select_all(action='DESELECT')
    joined.select_set(True)
    bpy.context.view_layer.objects.active = joined
    bpy.ops.export_scene.gltf(filepath=PROXY, export_format='GLB', use_selection=True, export_apply=True,
                              export_animations=False, export_skins=False, export_yup=True)
    ntri = sum(len(p.vertices) - 2 for p in joined.data.polygons)
    bpy.data.objects.remove(joined)
    print('FILLUV objects', len(objs), 'proxy tris', ntri)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('FILLUV SAVED', OUT)


if __name__ == '__main__':
    main()
