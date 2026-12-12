"""Round-4 picture ladder of the pelvis (headless Blender 5.3, EEVEE): GAME / CLOSE views and 2x / 4x / 8x zooms of
fixed spots, for a list of poses (brief X1 / X2). Renders RGBA PNG (transparent film) for the image metrics, then
`pelvis_v73_imgmetrics.py` writes the JPEGs (dark background composited) and deletes the PNGs.

    blender -b BLEND --python pelvis_v73_renders.py -- OUT_DIR [--poses a,b,..] [--spots a,b,..] [--zooms 2,4,8]
                                                             [--full] [--k JSON]

Poses (both legs, mirror anatomical angles; followers applied): rest, f-25, f0, f30, f45, f60, f75, f90, f110,
a-15, a15, a35, r-30, r30, f60a20, f90r20; or `act:<Action>:<frame>` (an action frame, e.g. the worst cycle
frame found by the verifier); or `L:<f>,<a>,<r>` / `R:<f>,<a>,<r>` (one leg).
Views: `--full` adds GAME (3.5511 m, 50 deg, yaw 45 / 135 / 270, pitch 9.73, arms shown) and CLOSE (1.4 m, 30 deg,
aimed at the Pelvis bone: back, back_left, left, front_left, front, below; arms hidden). Spots (target offset from
the Pelvis head, directions (yaw, pitch)); a zoom Z renders at 30 / Z deg from 1.4 m (true optical zoom).
File names: `<spot>_<pose>_<view>_<zoom>x.png`, `GAME_<pose>_y<yaw>.png`, `CLOSE_<pose>_<view>.png`.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:] if __name__ == '__main__' and '--' in sys.argv else []


def opt(name, default):
    return ARGS[ARGS.index(name) + 1] if name in ARGS else default


POSES = {
    'rest': {}, 'f-25': {'flex': -25}, 'f0': {'flex': 0}, 'f30': {'flex': 30}, 'f45': {'flex': 45},
    'f60': {'flex': 60}, 'f75': {'flex': 75}, 'f90': {'flex': 90}, 'f110': {'flex': 110},
    'a-15': {'abd': -15}, 'a15': {'abd': 15}, 'a35': {'abd': 35}, 'r-30': {'rot': -30}, 'r30': {'rot': 30},
    'f60a20': {'flex': 60, 'abd': 20}, 'f90r20': {'flex': 90, 'rot': 20},
}
SPOTS = {
    'butt': (Vector((0.0, 0.10, -0.01)), {'back': (0, 0), 'backlow': (15, -30), 'backleft': (45, 0)}),
    'sideL': (Vector((0.17, 0.0, 0.0)), {'left': (90, 5), 'frontleft': (130, 5), 'backleft': (50, 5)}),
    'creaseL': (Vector((0.08, -0.10, 0.02)), {'front': (165, 10), 'frontleft': (140, 0), 'below': (160, -50)}),
    'openingL': (Vector((0.07, 0.0, -0.06)), {'below': (180, -70), 'frontlow': (165, -35), 'backlow': (15, -35)}),
    'beltback': (Vector((0.0, 0.11, 0.10)), {'back': (0, 10), 'backleft': (40, 10), 'backright': (320, 10)}),
    'sideR': (Vector((-0.17, 0.0, 0.0)), {'right': (270, 5), 'frontright': (230, 5), 'backright': (310, 5)}),
}
CLOSE_VIEWS = {'back': (0, 5), 'backleft': (45, 5), 'left': (90, 5), 'frontleft': (135, 5), 'front': (180, 5),
               'below': (180, -75)}


def arm_objects():
    names = set()
    for cname in ('Arms_Left', 'Arms_Right'):
        col = bpy.data.collections.get(cname)
        if col:
            names |= {o.name for o in col.all_objects}
    return names


def set_pose(arm, name):
    pc.clear_pose(arm)
    if name.startswith('act:'):
        _, act, fr = name.split(':')
        arm.animation_data_create()
        arm.animation_data.action = bpy.data.actions[act]
        f = float(fr)
        bpy.context.scene.frame_set(int(f), subframe=f - int(f))
    elif name[:2] in ('L:', 'R:'):
        f, a, r = (float(x) for x in name[2:].split(','))
        pc.set_hip(name[0], f, a, r, arm)
        pc.apply_followers(arm)
    else:
        for s in 'LR':
            pc.set_hip(s, arm=arm, **POSES[name])
        pc.apply_followers(arm)
    bpy.context.view_layer.update()


def safe(name):
    return name.replace(':', '-').replace(',', '_')


def main():
    OUT = ARGS[0]
    pose_names = opt('--poses', ','.join(POSES)).split(',')
    spot_names = opt('--spots', ','.join(SPOTS)).split(',') if opt('--spots', 'x') != 'none' else []
    zooms = [int(z) for z in opt('--zooms', '2,4,8').split(',')]
    FULL = '--full' in ARGS
    K = json.loads(opt('--k', 'null'))
    os.makedirs(OUT, exist_ok=True)
    arm = pc.rig()
    if K:
        for b in arm.data.bones:
            base = b.name.rsplit('.', 1)[0]
            if base in K:
                b['k_flex'], b['k_abd'], b['k_rot'] = K[base]
    cam = pc.ensure_camera('_v73_cam', 30)
    pc.setup_render('EEVEE', (1280, 720), transparent=True)
    scene = bpy.context.scene
    scene.render.image_settings.color_mode = 'RGBA'
    for o in scene.objects:
        if o.name.startswith('_') and o.type in ('MESH', 'CURVE'):
            o.hide_render = True
    arms = arm_objects()
    n = 0
    for pname in pose_names:
        set_pose(arm, pname)
        pn = safe(pname)
        head = arm.matrix_world @ arm.pose.bones['Pelvis'].head
        if FULL:
            for o in scene.objects:
                if o.name in arms:
                    o.hide_render = False
            cam.data.angle = math.radians(50)
            for yaw in (45, 135, 270):
                pc.aim(cam, pc.view_eye(pc.GAME_TARGET, pc.GAME_DIST, yaw, 9.73), pc.GAME_TARGET)
                pc.render_to(os.path.join(OUT, f'GAME_{pn}_y{yaw:03d}.png'))
                n += 1
        for o in scene.objects:
            if o.name in arms:
                o.hide_render = True
        if FULL:
            cam.data.angle = math.radians(30)
            for vname, (yaw, pitch) in CLOSE_VIEWS.items():
                pc.aim(cam, pc.view_eye(head, 1.4, yaw, pitch), head)
                pc.render_to(os.path.join(OUT, f'CLOSE_{pn}_{vname}.png'))
                n += 1
        for sname in spot_names:
            off, dirs = SPOTS[sname]
            tgt = head + off
            for vname, (yaw, pitch) in dirs.items():
                for z in zooms:
                    cam.data.angle = math.radians(30.0 / z)
                    pc.aim(cam, pc.view_eye(tgt, 1.4, yaw, pitch), tgt)
                    pc.render_to(os.path.join(OUT, f'{sname}_{pn}_{vname}_{z}x.png'))
                    n += 1
        for o in scene.objects:
            if o.name in arms:
                o.hide_render = False
        print('V73R pose', pname, 'renders so far', n, flush=True)
    if arm.animation_data:
        arm.animation_data.action = None
    print('V73R DONE', n)


if __name__ == '__main__':
    main()
