"""v7 pelvis build, step 6: final k values + baked plate keys in EVERY action (headless Blender 5.3):

    blender -b IN.blend --python pelvis_bake.py -- OUT.blend K.json

K.json: {"Hip_Plate_Side": [k_flex, k_abd, k_rot], "Hip_Plate_Back": [...]} (same for both sides). The rule
(pelvis_common.plate_delta) is evaluated from the action's own hip curves at every integer frame of the action's
range and written as LINEAR quaternion keys on Hip_Plate_<kind>.<s> (existing plate curves are replaced). Actions
without hip curves get the rest value at every frame (every clip keys every bone, like the v6 helpers). Root, hip
and every other channel are not touched. Check: at every half frame, the slerp of the two neighbouring keys vs the
rule evaluated from the linearly interpolated hip curves; the largest difference is printed (gate 0.5 deg).
v7.2: motor spin bones (Hip_Motor.<s>, props spin_of / k_spin) are keyed the same way with pelvis_common.spin_quat.
Round 4 (v7.3): optional `--step S` (default 1; 0.5 = keys at every integer AND half frame). Two errors are printed:
- blender: slerp of neighbouring keys vs the rule at the midpoint of every key interval (Blender playback: the
  Leg_Cycle_* hip curves are BEZIER, the plate keys LINEAR, so they part between keys);
- game: what the glb plays (the exporter samples integer frames; Bevy slerps each joint's keys; every hip joint turns
  about one axis, so its angle interpolates linearly): slerp of the plate keys at frames f, f + 1 vs the rule at the
  mean hip angles, at every half frame. Per-action worst values go to `<OUT>.bake_errors.json`.
"""

import json
import math
import os
import sys

import bpy
from bpy_extras import anim_utils
from mathutils import Quaternion

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, KJSON = ARGS[0], ARGS[1]
STEP = float(ARGS[ARGS.index('--step') + 1]) if '--step' in ARGS else 1.0
K = json.load(open(KJSON))


def channelbag(action):
    slot = action.slots[0] if len(action.slots) else action.slots.new('OBJECT', 'Sentinel_Rig')
    return anim_utils.action_ensure_channelbag_for_slot(action, slot)


def hip_curves(cb, side):
    out = {}
    for key, (axis, _) in pc.HIP_AXES.items():
        path = f'pose.bones["{key}.{side}"].rotation_euler'
        out[key] = cb.fcurves.find(path, index=pc.AXIS_INDEX[axis])
    return out


def anat(fc, frame, key):
    if fc is None:
        return 0.0
    return math.degrees(fc.evaluate(frame)) * pc.HIP_AXES[key][1]


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    for b in arm.data.bones:
        base = b.name.rsplit('.', 1)[0]
        if base in K:
            b['k_flex'], b['k_abd'], b['k_rot'] = K[base]
    plates = [b for b in arm.data.bones if b.name.startswith('Hip_Plate_') or 'k_spin' in b]
    rest = {b.name: (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).to_quaternion() for b in plates}
    worst = (0.0, '')
    worst_game = (0.0, '')
    per_action = {}
    nkeys = 0
    for action in bpy.data.actions:
        cb = channelbag(action)
        f0, f1 = int(math.floor(action.frame_range[0])), int(math.ceil(action.frame_range[1]))
        n = int(round((f1 - f0) / STEP))
        frames = [f0 + i * STEP for i in range(n + 1)]
        ints = list(range(f0, f1 + 1))
        pa = per_action.setdefault(action.name, {'blender_deg': 0.0, 'game_deg': 0.0})
        for b in plates:
            side = b.name.rsplit('.', 1)[1]
            hc = hip_curves(cb, side)
            path = f'pose.bones["{b.name}"].rotation_quaternion'
            for i in range(4):
                old = cb.fcurves.find(path, index=i)
                if old:
                    cb.fcurves.remove(old)

            def rule(fr):
                f, a, r = (anat(hc[k], fr, k) for k in ('Hip_Flex', 'Hip_Abd', 'Hip_Rot'))
                if 'k_spin' in b:
                    return pc.spin_quat(b['k_spin'], f)
                dq = pc.plate_delta(side, b['k_flex'], b['k_abd'], b['k_rot'], f, a, r, arm)
                q = rest[b.name].inverted() @ dq @ rest[b.name]
                return q
            qs = [rule(fr) for fr in frames]
            for i in range(1, len(qs)):  # keep the quaternion hemisphere continuous
                if qs[i].dot(qs[i - 1]) < 0:
                    qs[i] = -qs[i]
            for i in range(4):
                fc = cb.fcurves.new(path, index=i, group_name=b.name)
                fc.keyframe_points.add(len(frames))
                co = []
                for fr, q in zip(frames, qs):
                    co += [fr, q[i]]
                fc.keyframe_points.foreach_set('co', co)
                for kp in fc.keyframe_points:
                    kp.interpolation = 'LINEAR'
                fc.update()
            nkeys += len(frames)
            for j in range(len(frames) - 1):
                mid = (frames[j] + frames[j + 1]) / 2.0
                approx = qs[j].slerp(qs[j + 1], 0.5)
                exact = rule(mid)
                d = math.degrees(approx.rotation_difference(exact).angle)
                d = min(d, 360 - d)
                pa['blender_deg'] = max(pa['blender_deg'], d)
                if d > worst[0]:
                    worst = (d, f'{action.name} {b.name} {mid}')
            for fr in ints[:-1]:  # the glb: integer-frame samples, joint angles interpolated linearly
                ang0 = [anat(hc[k], fr, k) for k in ('Hip_Flex', 'Hip_Abd', 'Hip_Rot')]
                ang1 = [anat(hc[k], fr + 1, k) for k in ('Hip_Flex', 'Hip_Abd', 'Hip_Rot')]
                am = [(x + y) / 2.0 for x, y in zip(ang0, ang1)]

                def rule_ang(f, a, r):
                    if 'k_spin' in b:
                        return pc.spin_quat(b['k_spin'], f)
                    dq = pc.plate_delta(side, b['k_flex'], b['k_abd'], b['k_rot'], f, a, r, arm)
                    return rest[b.name].inverted() @ dq @ rest[b.name]
                q0, q1 = rule_ang(*ang0), rule_ang(*ang1)
                if q0.dot(q1) < 0:
                    q1 = -q1
                d = math.degrees(q0.slerp(q1, 0.5).rotation_difference(rule_ang(*am)).angle)
                d = min(d, 360 - d)
                pa['game_deg'] = max(pa['game_deg'], d)
                if d > worst_game[0]:
                    worst_game = (d, f'{action.name} {b.name} {fr + 0.5}')
    print('BAKE actions', len(bpy.data.actions), 'plate bones', len(plates), 'keys per channel', nkeys,
          'worst half-frame error deg', round(worst[0], 4), worst[1])
    print('BAKE step', STEP, 'worst blender (between keys) deg', round(worst[0], 4), worst[1], '| worst game (glb, half '
          'frames) deg', round(worst_game[0], 4), worst_game[1])
    json.dump({'step': STEP, 'blender_worst': worst, 'game_worst': worst_game, 'per_action': per_action},
              open(OUT + '.bake_errors.json', 'w'), indent=1)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('BAKE SAVED', OUT)


main()
