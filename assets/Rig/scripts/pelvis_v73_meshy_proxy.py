"""Meshy retexture plumbing for v7.3 parts (Blender 5.3; import from the live Blender or run headless):

    blender -b BLEND --python pelvis_v73_meshy_proxy.py -- proxy MATERIAL OUT.glb OBJECT [OBJECT ...]
    blender -b BLEND --python pelvis_v73_meshy_proxy.py -- apply MATERIAL MAPS_DIR OUT.blend

proxy: the OBJECTS get one shared UV atlas (smart project + pack on a joined world-space copy, written back loop by
loop) and the material MATERIAL (created if missing); the joined copy is exported as OUT.glb (Meshy retexture with
uv_mode "preserve" paints in that atlas, so its maps drop straight onto the real objects).
apply: MAPS_DIR holds base_color / metallic / roughness / normal PNGs of a Meshy task (names tex0_<key>.png); they are
packed and wired into MATERIAL as a glTF-friendly Principled BSDF (base colour sRGB, the others non-colour).
"""

import os
import sys

import bmesh
import bpy
import numpy as np


def ensure_material(name):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    return m


def proxy(mat_name, out_glb, names):
    objs = [bpy.data.objects[n] for n in names]
    mat = ensure_material(mat_name)
    bm = bmesh.new()
    for o in objs:
        me = o.data
        while len(me.uv_layers) > 1:
            me.uv_layers.remove(me.uv_layers[-1])
        if not me.uv_layers:
            me.uv_layers.new(name='UVMap')
        me.materials.clear()
        me.materials.append(mat)
        tmp = me.copy()
        tmp.transform(o.matrix_world)
        bm.from_mesh(tmp)
        bpy.data.meshes.remove(tmp)
    jme = bpy.data.meshes.new('_v73_proxy')
    bm.to_mesh(jme)
    bm.free()
    joined = bpy.data.objects.new('_v73_proxy', jme)
    bpy.context.scene.collection.objects.link(joined)
    bpy.ops.object.select_all(action='DESELECT')
    joined.select_set(True)
    bpy.context.view_layer.objects.active = joined
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=0.004, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.004, rotate=True)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv = np.empty(len(jme.loops) * 2)
    jme.uv_layers[0].data.foreach_get('uv', uv)
    uv = uv.reshape(-1, 2)
    off = 0
    for o in objs:
        n = len(o.data.loops)
        o.data.uv_layers.active.data.foreach_set('uv', uv[off:off + n].ravel())
        off += n
    jme.materials.clear()
    jme.materials.append(mat)
    bpy.ops.object.select_all(action='DESELECT')
    joined.select_set(True)
    bpy.context.view_layer.objects.active = joined
    bpy.ops.export_scene.gltf(filepath=out_glb, export_format='GLB', use_selection=True, export_apply=True,
                              export_animations=False, export_skins=False, export_yup=True)
    ntri = sum(len(p.vertices) - 2 for p in jme.polygons)
    bpy.data.objects.remove(joined)
    bpy.data.meshes.remove(jme)
    print('V73PROXY', mat_name, len(objs), 'objects', ntri, 'tris ->', out_glb, os.path.getsize(out_glb), flush=True)


def apply(mat_name, maps_dir):
    m = ensure_material(mat_name)
    nt = m.node_tree
    for n in list(nt.nodes):
        if n.type not in ('BSDF_PRINCIPLED', 'OUTPUT_MATERIAL'):
            nt.nodes.remove(n)
    bsdf = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED')
    maps = {}
    for key, colour in (('base_color', True), ('metallic', False), ('roughness', False), ('normal', False)):
        p = os.path.join(maps_dir, f'tex0_{key}.png')
        if not os.path.exists(p):
            continue
        img = bpy.data.images.get(f'{mat_name}_{key}')
        if img:
            bpy.data.images.remove(img)
        img = bpy.data.images.load(p)
        img.name = f'{mat_name}_{key}'
        img.colorspace_settings.name = 'sRGB' if colour else 'Non-Color'
        img.pack()
        tex = nt.nodes.new('ShaderNodeTexImage')
        tex.image = img
        maps[key] = tex
    if 'base_color' in maps:
        nt.links.new(maps['base_color'].outputs['Color'], bsdf.inputs['Base Color'])
    if 'metallic' in maps:
        nt.links.new(maps['metallic'].outputs['Color'], bsdf.inputs['Metallic'])
    if 'roughness' in maps:
        nt.links.new(maps['roughness'].outputs['Color'], bsdf.inputs['Roughness'])
    if 'normal' in maps:
        nm = nt.nodes.new('ShaderNodeNormalMap')
        nt.links.new(maps['normal'].outputs['Color'], nm.inputs['Color'])
        nt.links.new(nm.outputs['Normal'], bsdf.inputs['Normal'])
    print('V73MAT', mat_name, sorted(maps), flush=True)


if __name__ == '__main__' and '--' in sys.argv:
    a = sys.argv[sys.argv.index('--') + 1:]
    if a[0] == 'proxy':
        proxy(a[1], a[2], a[3:])
    elif a[0] == 'apply':
        apply(a[1], a[2])
        bpy.ops.wm.save_as_mainfile(filepath=a[3], compress=True)
