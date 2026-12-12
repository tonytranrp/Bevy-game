"""Blockout of the v7 hip actuator and its Meshy reference renders (headless Blender, NEW empty scene):

    blender -b --factory-startup --python pelvis_motor_blockout.py -- OUT_DIR

Model units: metres, drum axis = +X (outward), centre of the outer face at the origin. Sizes are the measured fit
(see LOG): window radius 36 mm in the cuff, stator ring r 26..35 mm, rotor r 25 mm, drum depth 32 mm.
Writes motor_blockout.glb and front / three-quarter / side / back renders (1024 x 1024, neutral grey background).
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

OUT = sys.argv[sys.argv.index('--') + 1]
os.makedirs(OUT, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def material(name, color, metal, rough, emit=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    b.inputs['Base Color'].default_value = (*color, 1)
    b.inputs['Metallic'].default_value = metal
    b.inputs['Roughness'].default_value = rough
    if emit:
        b.inputs['Emission Color'].default_value = (*emit, 1)
        b.inputs['Emission Strength'].default_value = 2.0
    return m


GUN = material('gunmetal', (0.05, 0.05, 0.055), 0.0, 0.45)       # painted armour: non-metal
STEEL = material('machined', (0.35, 0.35, 0.37), 1.0, 0.32)      # bare machined metal
DARK = material('dark', (0.02, 0.02, 0.022), 0.6, 0.5)
RED = material('red_accent', (0.5, 0.02, 0.02), 0.0, 0.4, emit=(0.6, 0.0, 0.0))


def cyl(name, r, depth, x0, mat, verts=64, bevel=0.0):
    bpy.ops.mesh.primitive_cylinder_add(vertices=verts, radius=r, depth=depth,
                                        location=(x0 - depth / 2, 0, 0), rotation=(0, math.pi / 2, 0))
    o = bpy.context.active_object
    o.name = name
    o.data.materials.append(mat)
    if bevel:
        mod = o.modifiers.new('bev', 'BEVEL')
        mod.width = bevel
        mod.segments = 2
    return o


def ring(name, r_out, r_in, depth, x0, mat, verts=64):
    o = cyl(name, r_out, depth, x0, mat, verts)
    cut = cyl(name + '_c', r_in, depth * 1.2, x0 + depth * 0.1, mat, verts)
    mod = o.modifiers.new('bool', 'BOOLEAN')
    mod.object = cut
    mod.operation = 'DIFFERENCE'
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier='bool')
    bpy.data.objects.remove(cut)
    return o


parts = []
parts.append(cyl('drum', 0.035, 0.032, -0.004, GUN, bevel=0.0015))                 # housing body (recessed)
parts.append(ring('stator_face', 0.035, 0.026, 0.006, 0.0, GUN))                    # outer ring face
parts.append(ring('stator_lip', 0.0355, 0.0335, 0.003, 0.0015, STEEL))              # machined rim
for i in range(8):                                                                   # ring bolts
    a = 2 * math.pi * i / 8 + math.pi / 8
    bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.0022, depth=0.003,
                                        location=(0.0012, 0.0305 * math.cos(a), 0.0305 * math.sin(a)),
                                        rotation=(0, math.pi / 2, 0))
    b = bpy.context.active_object
    b.data.materials.append(STEEL)
    parts.append(b)
parts.append(ring('red_line', 0.0262, 0.0255, 0.0012, 0.0006, RED))                 # red accent line
parts.append(cyl('rotor', 0.0245, 0.006, 0.0015, DARK, bevel=0.001))                # rotor disc
parts.append(cyl('rotor_hub', 0.009, 0.006, 0.0055, STEEL, bevel=0.001))            # hub
for i in range(6):                                                                   # rotor spokes
    a = 2 * math.pi * i / 6
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0.0025, 0.016 * math.cos(a), 0.016 * math.sin(a)),
                                    rotation=(a, 0, 0))
    sp = bpy.context.active_object
    sp.scale = (0.003, 0.003, 0.014)
    sp.rotation_euler = (a + math.pi / 2, 0, 0)
    sp.data.materials.append(GUN)
    parts.append(sp)
    bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.0016, depth=0.002,
                                        location=(0.0055, 0.0065 * math.cos(a + 0.5), 0.0065 * math.sin(a + 0.5)),
                                        rotation=(0, math.pi / 2, 0))
    bb = bpy.context.active_object
    bb.data.materials.append(STEEL)
    parts.append(bb)
for z in (0.012, -0.012):                                                            # cable ports at the back
    bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=0.004, depth=0.012,
                                        location=(-0.024, 0.036, z), rotation=(math.pi / 2, 0, 0))
    c = bpy.context.active_object
    c.data.materials.append(STEEL)
    parts.append(c)

for p in parts:
    p.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
for p in parts:
    for m in list(p.modifiers):
        bpy.context.view_layer.objects.active = p
        bpy.ops.object.modifier_apply(modifier=m.name)
bpy.ops.object.select_all(action='DESELECT')
for p in parts:
    p.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
bpy.ops.object.join()
motor = bpy.context.active_object
motor.name = 'motor_blockout'
bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, 'motor_blockout.glb'), export_format='GLB', use_selection=True)

# renders
scene.render.engine = 'BLENDER_EEVEE' if 'BLENDER_EEVEE' in [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties['engine'].enum_items] else 'BLENDER_EEVEE_NEXT'
scene.render.resolution_x = scene.render.resolution_y = 1024
world = bpy.data.worlds.new('w')
world.use_nodes = True
bg = next(n for n in world.node_tree.nodes if n.type == 'BACKGROUND')
bg.inputs[0].default_value = (0.55, 0.55, 0.57, 1)
scene.world = world
for nm, rot, en in (('k', (0.9, 0.2, 0.6), 4.0), ('f', (1.2, -0.3, 2.6), 1.5), ('r', (2.2, 0.0, -1.0), 2.0)):
    ld = bpy.data.lights.new(nm, 'SUN')
    ld.energy = en
    lo = bpy.data.objects.new(nm, ld)
    lo.rotation_euler = rot
    scene.collection.objects.link(lo)
cd = bpy.data.cameras.new('cam')
cd.lens = 85
cam = bpy.data.objects.new('cam', cd)
scene.collection.objects.link(cam)
scene.camera = cam
for name, d in (('front', Vector((1, 0, 0))), ('threequarter', Vector((0.7, -0.6, 0.35))),
                ('side', Vector((0.0, -1.0, 0.05))), ('back', Vector((-1, 0.15, 0.1)))):
    d = d.normalized()
    cam.location = d * 0.42 + Vector((-0.012, 0, 0))
    cam.rotation_euler = (-d).to_track_quat('-Z', 'Z').to_euler()
    scene.render.filepath = os.path.join(OUT, f'ref_{name}.png')
    bpy.ops.render.render(write_still=True)
print('BLOCKOUT DONE', len(motor.data.polygons))
