"""Before / after picture set of the pelvis (headless Blender 5.3, EEVEE 1280 x 720):

    blender -b Sentinel_Rig.blend --python pelvis_views.py -- OUT_DIR SET [SET ...]

SETs: rest, flex (-25 30 60 90 110), abd (35), rot (-30 30), cycles (mid-stride / deepest key of Walk, Run, Sprint,
Crouch, Kneel, Sit, JumpTuck), zoom (2-4x crops of the problem spots), game (GAME camera 8 yaws at pitch 10, Walk key).
Pelvis views: 10 named directions at 1.4 m, 30 deg FOV, aimed at the Pelvis bone; the arms are hidden there (they
hang over the hips); GAME views keep everything. Hip poses are set on BOTH legs (mirror-symmetric anatomical
angles); plate followers (v7) are applied from the pose. File names: <set>_<pose>_<view>.png.
"""

import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
K_OVERRIDE = None
if '--k' in ARGS:
    i = ARGS.index('--k')
    import json
    K_OVERRIDE = json.loads(ARGS[i + 1])
    ARGS = ARGS[:i] + ARGS[i + 2:]
OUT, SETS = ARGS[0], ARGS[1:]
os.makedirs(OUT, exist_ok=True)
CYCLES = {'Walk': 'Loco_Walk', 'Run': 'Loco_Run', 'Sprint': 'Loco_Sprint', 'Crouch': 'Leg_Cycle_Crouch',
          'Kneel': 'Leg_Cycle_Kneel', 'Sit': 'Leg_Cycle_Sit', 'JumpTuck': 'Leg_Cycle_JumpTuck'}
ZOOMS = {  # name: (target offset from the pelvis head, yaw, pitch, fov)
    'butt': (Vector((0.0, 0.10, -0.01)), 15, 0, 13),
    'side_L': (Vector((0.17, 0.0, 0.0)), 95, 5, 13),
    'front_crease_L': (Vector((0.08, -0.10, 0.02)), 160, 10, 12),
    'pouch_R': (Vector((-0.20, 0.0, -0.05)), 270, 5, 14),
    'belt_plates_back': (Vector((0.0, 0.11, 0.10)), 0, 10, 12),
    'belt_plates_front': (Vector((0.07, -0.11, 0.10)), 165, 5, 12),
}


def arm_objects():
    names = set()
    for cname in ('Arms_Left', 'Arms_Right'):
        col = bpy.data.collections.get(cname)
        if col:
            names |= {o.name for o in col.all_objects}
    return names


def pelvis_head(arm):
    return arm.matrix_world @ arm.pose.bones['Pelvis'].head


def pose_hips(arm, flex=0.0, abd=0.0, rot=0.0):
    pc.clear_pose(arm)
    for s in 'LR':
        pc.set_hip(s, flex, abd, rot, arm)
    pc.apply_followers(arm)
    bpy.context.view_layer.update()


def pose_action(arm, action, frame):
    pc.clear_pose(arm)
    arm.animation_data_create()
    arm.animation_data.action = action
    bpy.context.scene.frame_set(frame)
    bpy.context.view_layer.update()


def render_named(arm, cam, prefix, hide_arms=True, views=None):
    arms = arm_objects()
    for o in bpy.context.scene.objects:
        if o.name in arms:
            o.hide_render = hide_arms
    tgt = pelvis_head(arm) + Vector((0, 0, 0.0))
    cam.data.angle = math.radians(30)
    for name, (yaw, pitch) in pc.NAMED_VIEWS.items():
        if views and name not in views:
            continue
        pc.aim(cam, pc.view_eye(tgt, 1.4, yaw, pitch), tgt)
        pc.render_to(os.path.join(OUT, f'{prefix}_{name}.png'))
    for o in bpy.context.scene.objects:
        if o.name in arms:
            o.hide_render = False


def main():
    arm = pc.rig()
    if K_OVERRIDE:
        for b in arm.data.bones:
            base = b.name.rsplit('.', 1)[0]
            if base in K_OVERRIDE:
                b['k_flex'], b['k_abd'], b['k_rot'] = K_OVERRIDE[base]
    cam = pc.ensure_camera('_pv_cam', 30)
    pc.setup_render('EEVEE', (1280, 720))
    for o in bpy.context.scene.objects:  # temp helpers of other scripts never render
        if o.name.startswith('_') and o.type in ('MESH', 'CURVE'):
            o.hide_render = True
    for s in SETS:
        if s == 'rest':
            pose_hips(arm)
            render_named(arm, cam, 'rest_0')
        elif s == 'flex':
            for d in (-25, 30, 60, 90, 110):
                pose_hips(arm, flex=d)
                render_named(arm, cam, f'flex_{d}')
        elif s == 'abd':
            pose_hips(arm, abd=35)
            render_named(arm, cam, 'abd_35')
        elif s == 'rot':
            for d in (-30, 30):
                pose_hips(arm, rot=d)
                render_named(arm, cam, f'rot_{d}')
        elif s == 'cycles':
            for short, act in CYCLES.items():
                action = bpy.data.actions.get(act)
                if action is None:
                    continue
                frame, val = pc.eval_frame_max(action, 'Hip_Flex.L', arm)
                pose_action(arm, action, frame)
                render_named(arm, cam, f'cycle_{short}')
                print('CYCLE', short, act, 'frame', frame, 'Hip_Flex.L', round(val, 1))
            arm.animation_data.action = None
        elif s == 'zoom':
            for pose_name, kw in (('rest', {}), ('flex60', {'flex': 60}), ('flex-25', {'flex': -25}),
                                  ('abd35', {'abd': 35}), ('rot30', {'rot': 30})):
                pose_hips(arm, **kw)
                arms = arm_objects()
                for o in bpy.context.scene.objects:
                    if o.name in arms:
                        o.hide_render = True
                for zname, (off, yaw, pitch, fov) in ZOOMS.items():
                    tgt = pelvis_head(arm) + off
                    cam.data.angle = math.radians(fov)
                    pc.aim(cam, pc.view_eye(tgt, 1.4, yaw, pitch), tgt)
                    pc.render_to(os.path.join(OUT, f'zoom_{zname}_{pose_name}.png'))
                for o in bpy.context.scene.objects:
                    if o.name in arms:
                        o.hide_render = False
        elif s == 'zoom2':  # round-3 close set: deep flex, abduction, both rotations
            keep = ('butt', 'side_L', 'front_crease_L', 'belt_plates_back')
            for pose_name, kw in (('flex60', {'flex': 60}), ('flex90', {'flex': 90}), ('flex110', {'flex': 110}),
                                  ('abd35', {'abd': 35}), ('rot30', {'rot': 30}), ('rot-30', {'rot': -30})):
                pose_hips(arm, **kw)
                arms = arm_objects()
                for o in bpy.context.scene.objects:
                    if o.name in arms:
                        o.hide_render = True
                for zname in keep:
                    off, yaw, pitch, fov = ZOOMS[zname]
                    tgt = pelvis_head(arm) + off
                    cam.data.angle = math.radians(fov)
                    pc.aim(cam, pc.view_eye(tgt, 1.4, yaw, pitch), tgt)
                    pc.render_to(os.path.join(OUT, f'z2_{zname}_{pose_name}.png'))
                for o in bpy.context.scene.objects:
                    if o.name in arms:
                        o.hide_render = False
        elif s == 'cyc2':  # Walk / Run / Crouch deepest key, close back three-quarter + side
            for short in ('Walk', 'Run', 'Crouch'):
                action = bpy.data.actions[CYCLES[short]]
                frame, _ = pc.eval_frame_max(action, 'Hip_Flex.L', arm)
                pose_action(arm, action, frame)
                render_named(arm, cam, f'c2_{short}', views=('back_left', 'left', 'back_right'))
            arm.animation_data.action = None
        elif s == 'game':
            action = bpy.data.actions['Loco_Walk']
            frame, _ = pc.eval_frame_max(action, 'Hip_Flex.L', arm)
            pose_action(arm, action, frame)
            cam.data.angle = math.radians(50)
            for yaw in range(0, 360, 45):
                pc.aim(cam, pc.view_eye(pc.GAME_TARGET, pc.GAME_DIST, yaw, 9.73), pc.GAME_TARGET)
                pc.render_to(os.path.join(OUT, f'game_walk_y{yaw:03d}.png'))
            arm.animation_data.action = None
    print('VIEWS DONE')


main()
