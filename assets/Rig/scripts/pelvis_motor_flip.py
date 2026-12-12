"""v7 pelvis fix: turn the hip actuators hub-side out (headless Blender 5.3):

    blender -b IN.blend --python pelvis_motor_flip.py -- OUT.blend

pelvis_motor.py picked the drum's front by the axial reach of its central vertices; on the Meshy model that put
the flat back outward (after/zoom: a plain dark disc). Both parts of each side turn 180 deg about an axis
perpendicular to the drum axis through the drum's mid-plane, so the drum keeps its slab and its axis (the rotor
still spins on the flex axis) with the hub, spokes, bolts and red light facing out.
"""

import sys

import bpy
from mathutils import Matrix, Vector

OUT = sys.argv[sys.argv.index('--') + 1]
arm = bpy.data.objects['Sentinel_Rig']
for s, side in (('L', 'Left'), ('R', 'Right')):
    b = arm.data.bones[f'Hip_Flex.{s}']
    pivot = arm.matrix_world @ b.head_local
    ax = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).col[0].normalized()
    if (ax.x > 0) != (s == 'L'):
        ax = -ax
    obs = [bpy.data.objects[f'{side}_Hip_Motor_{k}'] for k in ('Stator', 'Rotor')]
    vals = [(ob.matrix_world @ v.co - pivot).dot(ax) for ob in obs for v in ob.data.vertices]
    mid = pivot + ax * (min(vals) + max(vals)) / 2
    perp = ax.cross(Vector((0, 0, 1))).normalized()
    flip = Matrix.Translation(mid) @ Matrix.Rotation(3.141592653589793, 4, perp) @ Matrix.Translation(-mid)
    for ob in obs:
        m = ob.matrix_world.inverted() @ flip @ ob.matrix_world
        ob.data.transform(m)
        ob.data.update()
    print('FLIP', side, 'slab', round(min(vals), 4), round(max(vals), 4))
bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
print('FLIP SAVED', OUT)
