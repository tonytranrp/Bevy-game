"""v7 pelvis build, step 5: the Meshy maps onto the fill material (headless Blender 5.3):

    blender -b IN.blend --python pelvis_fill_material.py -- OUT.blend MAPS_DIR [MATERIAL]

MAPS_DIR holds tex0_base_color.png, tex0_metallic.png, tex0_roughness.png, tex0_normal.png of a Meshy retexture
task (painted in our UV atlas: enable_original_uv). The images are packed into the blend and wired as a glTF-friendly
Principled BSDF (base colour sRGB; metallic / roughness / normal non-colour) on MATERIAL (default Pelvis_Fill).
"""

import os
import sys

import bpy

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, MAPS = ARGS[0], ARGS[1]
MAT = ARGS[2] if len(ARGS) > 2 else 'Pelvis_Fill'


def image(path, name, colour):
    img = bpy.data.images.get(name)
    if img:
        bpy.data.images.remove(img)
    img = bpy.data.images.load(path)
    img.name = name
    img.colorspace_settings.name = 'sRGB' if colour else 'Non-Color'
    img.pack()
    return img


m = bpy.data.materials[MAT]
m.use_nodes = True
nt = m.node_tree
for n in list(nt.nodes):
    if n.type not in ('BSDF_PRINCIPLED', 'OUTPUT_MATERIAL'):
        nt.nodes.remove(n)
bsdf = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED')
uv = nt.nodes.new('ShaderNodeUVMap')
uv.uv_map = ''
maps = {}
for key, colour in (('base_color', True), ('metallic', False), ('roughness', False), ('normal', False)):
    p = os.path.join(MAPS, f'tex0_{key}.png')
    if not os.path.exists(p):
        continue
    tex = nt.nodes.new('ShaderNodeTexImage')
    tex.image = image(p, f'{MAT}_{key}', colour)
    nt.links.new(uv.outputs['UV'], tex.inputs['Vector'])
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
print('FILLMAT', MAT, sorted(maps))
bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
print('FILLMAT SAVED', OUT)
