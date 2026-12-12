"""Round-4 video frames in chunks (Blender 5.3; headless, or the live Blender via `frames()` so each call stays short).
Same cameras as pelvis_video.py, but GAME follows the body (x / y of the Pelvis bone; 3.5511 m, yaw 45, pitch 9.73,
50 deg, arms shown) and CLOSE (1.4 m, yaw 60,
pitch 5, 30 deg, aimed at the Pelvis bone, arms hidden).

    blender -b BLEND --python pelvis_v73_video.py -- OUT_DIR W H CLIP[:first:last] [CLIP ...]
    ffmpeg -framerate 24 -i OUT_DIR/<clip>_<cam>_%04d.png -c:v libx264 -pix_fmt yuv420p -crf 20 <clip>_<cam>.mp4

CLIP: an action (one loop: every frame of its range but the last) or `sweep` (both legs: flex 0 -> 110 -> -25 -> 0,
abd 0 -> 35 -> 0, rot 0 -> -30 -> 30 -> 0, 2 deg per frame = 1/4 speed at 24 fps; followers applied).
"""

import math
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402


def arm_objects():
    names = set()
    for cname in ('Arms_Left', 'Arms_Right'):
        col = bpy.data.collections.get(cname)
        if col:
            names |= {o.name for o in col.all_objects}
    return names


def sweep_poses():
    seq = []
    for a, b in ((0, 110), (110, -25), (-25, 0)):
        st = 2 if b > a else -2
        seq += [('flex', v) for v in range(a, b, st)]
    seq += [('abd', v) for v in list(range(0, 35, 2)) + list(range(35, 0, -2))]
    seq += [('rot', v) for v in list(range(0, -30, -2)) + list(range(-30, 30, 2)) + list(range(30, 0, -2))]
    return seq


def clip_frames(clip):
    if clip == 'sweep':
        return sweep_poses()
    action = bpy.data.actions[clip]
    s0, s1 = int(action.frame_range[0]), int(action.frame_range[1])
    return list(range(s0, s1))


def frames(out, w, h, clip, first=0, last=None, cams=('GAME', 'CLOSE')):
    """Renders frames [first, last) of CLIP for CAMS into OUT; returns the number rendered."""
    os.makedirs(out, exist_ok=True)
    arm = pc.rig()
    cam = pc.ensure_camera('_vid_cam', 50)
    pc.setup_render('EEVEE', (w, h))
    bpy.context.scene.eevee.taa_render_samples = 16
    arms = arm_objects()
    seq = clip_frames(clip)
    last = len(seq) if last is None else min(last, len(seq))
    n = 0
    for cam_name in cams:
        for o in bpy.context.scene.objects:
            if o.name in arms:
                o.hide_render = cam_name == 'CLOSE'
        for i in range(first, last):
            fr = seq[i]
            pc.clear_pose(arm)
            arm.animation_data_create()
            if clip == 'sweep':
                kind, v = fr
                arm.animation_data.action = None
                for s in 'LR':
                    pc.set_hip(s, **{kind: v})
                pc.apply_followers(arm)
            else:
                arm.animation_data.action = bpy.data.actions[clip]
                bpy.context.scene.frame_set(fr)
            bpy.context.view_layer.update()
            if cam_name == 'GAME':
                cam.data.angle = math.radians(50)
                root = arm.matrix_world @ arm.pose.bones['Pelvis'].head
                tgt = pc.GAME_TARGET.copy()
                tgt.x, tgt.y = root.x, root.y  # follow the body like the game camera (the Loco clips move Root)
                pc.aim(cam, pc.view_eye(tgt, pc.GAME_DIST, 45, 9.73), tgt)
            else:
                tgt = arm.matrix_world @ arm.pose.bones['Pelvis'].head
                cam.data.angle = math.radians(30)
                pc.aim(cam, pc.view_eye(tgt, 1.4, 60, 5), tgt)
            pc.render_to(os.path.join(out, f'{clip}_{cam_name}_{i:04d}.png'))
            n += 1
        for o in bpy.context.scene.objects:
            if o.name in arms:
                o.hide_render = False
    if arm.animation_data:
        arm.animation_data.action = None
    return n


if __name__ == '__main__' and '--' in sys.argv:
    a = sys.argv[sys.argv.index('--') + 1:]
    for spec in a[3:]:
        parts = spec.split(':')
        f0 = int(parts[1]) if len(parts) > 1 else 0
        f1 = int(parts[2]) if len(parts) > 2 else None
        print('V73VID', spec, frames(a[0], int(a[1]), int(a[2]), parts[0], f0, f1), 'frames', flush=True)
