"""Frames of the cycle / sweep videos (headless Blender 5.3, EEVEE); assemble with ffmpeg afterwards:

    blender -b BLEND --python pelvis_video.py -- OUT_DIR RES_W RES_H CLIP [CLIP ...]
    ffmpeg -framerate 24 -i OUT_DIR/<clip>_<cam>_%04d.png -c:v libx264 -pix_fmt yuv420p <clip>_<cam>.mp4

CLIP: an action name (every frame of its range, twice = two loops) or `sweep` (a slow hip sweep of both legs:
flex -25 -> 110 -> -25, abd 0 -> 35 -> 0, rot -30 -> 30 -> 0, 2 deg per frame; at 24 fps this is the 1/4-speed
demo pass). Cameras: GAME (3.5511 m behind-left three-quarter, yaw 45, pitch 9.73, 50 deg) and CLOSE (1.4 m, yaw 60,
pitch 5, 30 deg, aimed at the pelvis bone, arms hidden). Plate followers are applied in the sweep.
"""

import math
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, W, H, CLIPS = ARGS[0], int(ARGS[1]), int(ARGS[2]), ARGS[3:]
os.makedirs(OUT, exist_ok=True)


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


def main():
    arm = pc.rig()
    cam = pc.ensure_camera('_vid_cam', 50)
    pc.setup_render('EEVEE', (W, H))
    bpy.context.scene.eevee.taa_render_samples = 16
    arms = arm_objects()
    for clip in CLIPS:
        if clip == 'sweep':
            frames = sweep_poses()
        else:
            action = bpy.data.actions[clip]
            s0, s1 = int(action.frame_range[0]), int(action.frame_range[1])
            frames = list(range(s0, s1))  # one loop (ffmpeg -stream_loop repeats it)
        for cam_name in ('GAME', 'CLOSE'):
            for o in bpy.context.scene.objects:
                if o.name in arms:
                    o.hide_render = cam_name == 'CLOSE'
            for i, fr in enumerate(frames):
                pc.clear_pose(arm)
                if clip == 'sweep':
                    kind, v = fr
                    for s in 'LR':
                        pc.set_hip(s, **{kind: v})
                    pc.apply_followers(arm)
                    arm.animation_data_create()
                    arm.animation_data.action = None
                else:
                    arm.animation_data_create()
                    arm.animation_data.action = bpy.data.actions[clip]
                    bpy.context.scene.frame_set(fr)
                bpy.context.view_layer.update()
                if cam_name == 'GAME':
                    cam.data.angle = math.radians(50)
                    pc.aim(cam, pc.view_eye(pc.GAME_TARGET, pc.GAME_DIST, 45, 9.73), pc.GAME_TARGET)
                else:
                    tgt = arm.matrix_world @ arm.pose.bones['Pelvis'].head
                    cam.data.angle = math.radians(30)
                    pc.aim(cam, pc.view_eye(tgt, 1.4, 60, 5), tgt)
                pc.render_to(os.path.join(OUT, f'{clip}_{cam_name}_{i:04d}.png'))
            for o in bpy.context.scene.objects:
                if o.name in arms:
                    o.hide_render = False
        print('VIDEO', clip, len(frames), 'frames')
    print('VIDEO DONE')


main()
