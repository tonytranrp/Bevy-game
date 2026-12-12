"""Bake error of the plate / motor follower keys, as baked (Blender 5.3; headless or live via `measure()`):

    blender -b BLEND --python pelvis_v73_bakeerr.py -- OUT.json

Per action and follower bone (Hip_Plate_*, Hip_Motor.*):
- blender_deg: Blender playback between keys: at the midpoint of every key interval, the follower as Blender evaluates
  its (LINEAR) quaternion curves vs the rule applied to the hip curves evaluated there (the Leg_Cycle_* hip curves
  are BEZIER, so the two part between keys);
- game_deg: the glb (integer-frame samples, joints slerped by the engine; each hip joint turns about one axis, so its
  angle interpolates linearly): at every half frame, slerp of the follower's integer-frame values vs the rule at the
  mean hip angles of the two frames.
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


def measure(out=None, actions=None):
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    bones = [b for b in arm.data.bones if b.name.startswith('Hip_Plate_') or 'k_spin' in b]
    rest = {b.name: (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).to_quaternion() for b in bones}
    res = {}
    worst = {'blender': (0.0, ''), 'game': (0.0, '')}
    for action in bpy.data.actions:
        if actions and action.name not in actions:
            continue
        if not len(action.slots):
            continue
        cb = anim_utils.action_get_channelbag_for_slot(action, action.slots[0])
        if cb is None:
            continue
        f0, f1 = int(math.floor(action.frame_range[0])), int(math.ceil(action.frame_range[1]))
        rec = {'blender_deg': 0.0, 'game_deg': 0.0}
        for b in bones:
            side = b.name.rsplit('.', 1)[1]
            hc = {}
            for key, (axis, _) in pc.HIP_AXES.items():
                hc[key] = cb.fcurves.find(f'pose.bones["{key}.{side}"].rotation_euler', index=pc.AXIS_INDEX[axis])
            qc = [cb.fcurves.find(f'pose.bones["{b.name}"].rotation_quaternion', index=i) for i in range(4)]
            if any(c is None for c in qc):
                continue

            def ang(fr):
                return [0.0 if hc[k] is None else math.degrees(hc[k].evaluate(fr)) * pc.HIP_AXES[k][1]
                        for k in ('Hip_Flex', 'Hip_Abd', 'Hip_Rot')]

            def rule(f, a, r):
                if 'k_spin' in b:
                    return pc.spin_quat(b['k_spin'], f)
                dq = pc.plate_delta(side, b['k_flex'], b['k_abd'], b['k_rot'], f, a, r, arm)
                return rest[b.name].inverted() @ dq @ rest[b.name]

            def keyed(fr):
                return Quaternion([c.evaluate(fr) for c in qc]).normalized()

            def diff(q1, q2):
                d = math.degrees(q1.rotation_difference(q2).angle)
                return min(d, 360 - d)
            times = sorted({kp.co[0] for kp in qc[0].keyframe_points})
            for t0, t1 in zip(times, times[1:]):
                m = (t0 + t1) / 2.0
                d = diff(keyed(m), rule(*ang(m)))
                if d > rec['blender_deg']:
                    rec['blender_deg'] = d
                if d > worst['blender'][0]:
                    worst['blender'] = (d, f'{action.name} {b.name} {m}')
            for fr in range(f0, f1):
                q0, q1 = keyed(fr), keyed(fr + 1)
                if q0.dot(q1) < 0:
                    q1 = -q1
                a0, a1 = ang(fr), ang(fr + 1)
                d = diff(q0.slerp(q1, 0.5), rule(*[(x + y) / 2.0 for x, y in zip(a0, a1)]))
                if d > rec['game_deg']:
                    rec['game_deg'] = d
                if d > worst['game'][0]:
                    worst['game'] = (d, f'{action.name} {b.name} {fr + 0.5}')
        res[action.name] = {k: round(v, 4) for k, v in rec.items()}
    rep = {'worst': worst, 'per_action': res}
    if out:
        json.dump(rep, open(out, 'w'), indent=1)
    print('BAKEERR worst blender', round(worst['blender'][0], 4), worst['blender'][1], '| game', round(worst['game'][0], 4),
          worst['game'][1], flush=True)
    return rep


if __name__ == '__main__' and '--' in sys.argv:
    measure(sys.argv[sys.argv.index('--') + 1])
