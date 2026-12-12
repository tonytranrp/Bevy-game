"""v7 pelvis data: adds hip_plates_v7 / hip_motor_v7 / v7 notes to the leg JSONs and re-validates (headless):

    blender -b Sentinel_Rig.blend --python pelvis_json.py -- KSEARCH.json [--check]

Additive only: no field the game reads (schema, side, bones, helpers_v6, followers) is renamed, removed or changed.
With --check nothing is written; the JSON is compared with the scene (bone heads, axes, k, parents, objects and
their bones) and the mismatch count is printed.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
KSEARCH = ARGS[0]
CHECK = '--check' in ARGS
RIG = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def g(v):
    return [round(v[0], 7), round(v[2], 7), round(-v[1], 7)]


def b3(v):
    return [round(x, 7) for x in v]


def bone_of(ob):
    if ob.parent_type == 'BONE':
        return ob.parent_bone
    groups = [vg.name for vg in ob.vertex_groups]
    return groups[0] if len(groups) == 1 else groups


def section(side, ksearch):
    s = side[0]
    arm = pc.rig()
    axes, pivot = pc.hip_axes_world(s, arm)
    bones = {}
    for kind, parts in (('Side', [f'{side}_Hip_Plate_Side', f'{side}_Hip_Plate_Side_Fill', f'{side}_Hip_Plate_Side_Skin']),
                        ('Back', [f'{side}_Hip_Plate_Back', f'{side}_Hip_Plate_Back_Fill', f'{side}_Hip_Plate_Back_Skin'])):
        b = arm.data.bones[f'Hip_Plate_{kind}.{s}']
        rq = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).to_quaternion()
        bones[b.name] = {
            'parent': b.parent.name, 'head_blender_m': b3(arm.matrix_world @ b.head_local),
            'head_gltf_m': g(arm.matrix_world @ b.head_local),
            'pivot': 'hip pivot' if kind == 'Side' else 'hinge at the butt plate top edge (v7.1)',
            'rest_rotation_blender_wxyz': b3(rq), 'deform': b.use_deform,
            'follow_of': b['follow_of'].split(','),
            'k': {'flex': b['k_flex'], 'abd': b['k_abd'], 'rot': b['k_rot']},
            'clamp_deg': b['clamp_deg'], 'parts': parts,
        }
    mb = arm.data.bones[f'Hip_Motor.{s}']
    motor = {
        'stator': {'object': f'{side}_Hip_Motor_Stator', 'bone': f'Hip_Rot.{s}',
                   'note': 'v7.2: moves with the cuff (its window is on Hip_Rot), so the drum never leaves the window'},
        'rotor': {'object': f'{side}_Hip_Motor_Rotor', 'bone': mb.name,
                  'note': 'v7.2: on the spin bone below; relative to the drum it turns by the flex pose angle like '
                          'v7.1 (where it was on Hip_Flex and the drum on Pelvis)'},
        'spin_bone': {
            'name': mb.name, 'parent': mb.parent.name, 'head_blender_m': b3(arm.matrix_world @ mb.head_local),
            'head_gltf_m': g(arm.matrix_world @ mb.head_local), 'deform': mb.use_deform,
            'rest_rotation_blender_wxyz': b3((arm.matrix_world.to_3x3() @ mb.matrix_local.to_3x3()).to_quaternion()),
            'spin_of': mb['spin_of'], 'k_spin': mb['k_spin'],
            'rule': 'local pose rotation = R(local +Y, k_spin * flex_pose) with flex_pose = anatomical flex * '
                    'anat_sign of Hip_Flex (radians); local +Y = the rest flex axis (axis_world_*); no translation. '
                    'Baked in every action like the plates.'},
        'window_fills': [f'{side}_01_Hip_Window_Fill', f'{side}_02_Thigh_Window_Fill'],
        'bezel': {'object': f'{side}_Hip_Motor_Bezel', 'bone': f'Hip_Rot.{side[0]}'},
        'axis_world_blender': b3(axes['Hip_Flex']), 'axis_world_gltf': g(axes['Hip_Flex']),
        'pivot_blender_m': b3(pivot), 'stator_radius_m': 0.035, 'window_radius_m': 0.0365,
        'source': 'Meshy multi-image-to-3d 01a25d6d-0b2d-7660-906a-5193c9e1309c (meshy-7.5), retextured '
                  '01a25d71-55f7-7515-8d19-0d2c9ea1ae82 in the armour style; see _inspection_pelvis/meshy/LEDGER.md',
    }
    for part in ('stator', 'rotor'):
        ob = bpy.data.objects.get(motor[part]['object'])
        motor[part]['triangles'] = sum(len(p.vertices) - 2 for p in ob.data.polygons) if ob else None
    plates = {
        'rule': 'world delta of a plate bone (about its own head: the hip pivot for Hip_Plate_Side, the hinge on the butt '
                'plate top edge for Hip_Plate_Back (v7.1); rest hip axes) = R(axis_flex, k.flex * flex_pose) '
                '* R(axis_abd, k.abd * abd_pose) * R(axis_rot, k.rot * rot_pose); *_pose = anatomical angle * '
                'anat_sign of Hip_Flex / Hip_Abd / Hip_Rot (pose radians); same nesting as the hip chain. '
                'Local pose rotation = rest^-1 * delta * rest (rest = rest_rotation_blender_wxyz; the bone head is '
                'the pivot, so no translation). Optional clamp_deg > 0 limits the delta angle.',
        'pivot_blender_m': b3(pivot), 'pivot_gltf_m': g(pivot),
        'axes_world_blender': {k: b3(v) for k, v in axes.items()},
        'axes_world_gltf': {k: g(v) for k, v in axes.items()},
        'anat_sign': {k: v[1] for k, v in pc.HIP_AXES.items()},
        'bones': bones,
        'baked': 'keyed in every action at every frame of its range with the evaluated rule (LINEAR quaternion '
                 'keys); half-frame slerp vs rule <= 0.5 deg',
        'k_search': ksearch,
    }
    return plates, motor


def main():
    ks = json.load(open(KSEARCH))
    mism = 0
    for side, fname in (('Left', 'leg_left_joints.json'), ('Right', 'leg_right_joints.json')):
        path = os.path.join(RIG, fname)
        d = json.load(open(path))
        plates, motor = section(side, ks)
        if CHECK:
            arm = pc.rig()
            for bname, spec in d.get('hip_plates_v7', {}).get('bones', {}).items():
                b = arm.data.bones.get(bname)
                if b is None:
                    mism += 1
                    print('MISMATCH missing bone', bname)
                    continue
                if (Vector(spec['head_blender_m']) - arm.matrix_world @ b.head_local).length > 1e-6:
                    mism += 1
                    print('MISMATCH head', bname)
                for key, prop in (('flex', 'k_flex'), ('abd', 'k_abd'), ('rot', 'k_rot')):
                    if abs(spec['k'][key] - b[prop]) > 1e-9:
                        mism += 1
                        print('MISMATCH k', bname, key)
                if spec['parent'] != b.parent.name:
                    mism += 1
                for part in spec['parts']:
                    ob = bpy.data.objects.get(part)
                    if ob is None or bone_of(ob) != bname:
                        mism += 1
                        print('MISMATCH part', part)
            sb = d.get('hip_motor_v7', {}).get('spin_bone', {})
            mbn = arm.data.bones.get(sb.get('name', ''))
            if mbn is None or (Vector(sb['head_blender_m']) - arm.matrix_world @ mbn.head_local).length > 1e-6                     or abs(sb['k_spin'] - mbn['k_spin']) > 1e-9 or sb['parent'] != mbn.parent.name:
                mism += 1
                print('MISMATCH motor spin bone')
            for part in ('stator', 'rotor'):
                spec = d.get('hip_motor_v7', {}).get(part, {})
                ob = bpy.data.objects.get(spec.get('object', ''))
                if ob is None or bone_of(ob) != spec.get('bone'):
                    mism += 1
                    print('MISMATCH motor', part)
            # old fields the game reads still match the scene
            for b in d['bones']:
                bb = arm.data.bones.get(b['name'])
                if bb is None or (Vector(b['head_blender_m']) - arm.matrix_world @ bb.head_local).length > 1e-6:
                    mism += 1
                    print('MISMATCH v6 bone', b['name'])
            continue
        d['hip_plates_v7'] = plates
        d['hip_motor_v7'] = motor
        d['v7_notes'] = {
            'date': '2026-12-09',
            'what': 'pelvis rebuilt: Body_Torso split along the plate grooves into Pelvis_Belt / Pelvis_Centre '
                    '(bone Pelvis) and per side Hip_Plate_Side / Hip_Plate_Back (follower bones above); cuff '
                    '(01_Hip), 02_Thigh and Thigh_Strap rigid on Hip_Rot (no hip deform band any more); fills '
                    '(*_Fill, *_Skin, *_Window_Fill, ball / socket / caps; v7.2: armour materials, see v7_2); hip '
                    'actuators (hip_motor_v7).',
            'superseded': 'deform_bands_v6 Hip_Rot chain and weights_v6 of 01_Hip / 02_Thigh / Thigh_Strap: these '
                          'parts now have one weight (Hip_Rot) on every vertex. helpers_v6 (Hip_Flex_H, Hip_Abd_H, '
                          'Hip_Half) stay keyed and valid but carry no weights.',
            'game': 'the clips carry baked plate keys; for exact blends compute hip_plates_v7 live like the helpers '
                    '(HANDOFF_M.md).',
            'v7_2': '2026-12-10: motor stator on Hip_Rot (its window is on the cuff), rotor on the new spin bone '
                    'Hip_Motor.<s> (hip_motor_v7.spin_bone, baked); every fill (ball, socket, cuff caps, walls, '
                    'skins, cups, bezel) uses the armour materials (Material.050 / Body_Armour_Torso / '
                    'Material.001), Pelvis_Fill removed; Hip_Plate_Side k = 0.85 / 0.5 / 0.1.',
        }
        with open(path, 'w', newline='\n') as f:
            json.dump(d, f, indent=1)
            f.write('\n')
        print('JSON WROTE', fname)
    if CHECK:
        print('JSON CHECK mismatches', mism)


main()
