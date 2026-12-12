"""Shared helpers of the v7 pelvis scripts (headless Blender 5.3): poses, cameras, render setup.

Imported by the other `pelvis_*.py` scripts (they put this folder on `sys.path`). Conventions (README "v6 legs"):
character faces -Y, Left = +X, metres; pose angle = anatomical angle x `anat_sign` about the bone's `rig_axis`
(Euler XYZ). GAME camera: target = pelvis x/y at ground + 1.0 m, 3.5511 m away, 50 deg vertical FOV, 1280 x 720,
yaw 0 = behind (+Y), positive yaw toward the character's left (+X).
"""

import math

import bpy
from mathutils import Euler, Matrix, Quaternion, Vector

ARM_NAME = 'Sentinel_Rig'
SOLE_Z = -0.95142
GAME_TARGET = Vector((0.0, -0.0087, SOLE_Z + 1.0))
GAME_DIST = 3.5511
CLOSE_DIST = 1.4
PELVIS_TARGET = Vector((0.0, 0.0, 0.0))

# Anatomical sign and axis of the hip bones (from leg_*_joints.json; identical both sides).
HIP_AXES = {'Hip_Flex': ('X', -1), 'Hip_Abd': ('X', -1), 'Hip_Rot': ('Y', 1)}
AXIS_INDEX = {'X': 0, 'Y': 1, 'Z': 2}

NAMED_VIEWS = {
    # name: (yaw deg, pitch deg); yaw 0 = behind (+Y), 90 = character left (+X), 180 = front.
    'back': (0, 5), 'back_left': (45, 5), 'left': (90, 5), 'front_left': (135, 5),
    'front': (180, 5), 'front_right': (225, 5), 'right': (270, 5), 'back_right': (315, 5),
    'below': (180, -75), 'above': (180, 75),
}


def rig():
    return bpy.data.objects[ARM_NAME]


def clear_pose(arm=None):
    arm = arm or rig()
    if arm.animation_data:
        arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.rotation_euler = (0.0, 0.0, 0.0)
        pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        pb.location = (0.0, 0.0, 0.0)
        pb.scale = (1.0, 1.0, 1.0)


def set_anat(bone, deg, arm=None):
    """Sets one main hip bone (e.g. 'Hip_Flex.L') to an anatomical angle in degrees."""
    arm = arm or rig()
    key = bone.split('.')[0]
    axis, sign = HIP_AXES[key]
    pb = arm.pose.bones[bone]
    if pb.rotation_mode == 'QUATERNION':
        e = Euler((0.0, 0.0, 0.0), 'XYZ')
        e[AXIS_INDEX[axis]] = math.radians(deg * sign)
        pb.rotation_quaternion = e.to_quaternion()
    else:
        e = list(pb.rotation_euler)
        e[AXIS_INDEX[axis]] = math.radians(deg * sign)
        pb.rotation_euler = e


def set_hip(side, flex=0.0, abd=0.0, rot=0.0, arm=None):
    for key, deg in (('Hip_Flex', flex), ('Hip_Abd', abd), ('Hip_Rot', rot)):
        set_anat(f'{key}.{side}', deg, arm)


def read_anat(bone, arm=None):
    """Anatomical angle (deg) of a main hip bone from its current pose."""
    arm = arm or rig()
    key = bone.split('.')[0]
    axis, sign = HIP_AXES[key]
    pb = arm.pose.bones[bone]
    if pb.rotation_mode == 'QUATERNION':
        e = pb.rotation_quaternion.to_euler('XYZ')
    else:
        e = pb.rotation_euler
    return math.degrees(e[AXIS_INDEX[axis]]) * sign


def view_eye(target, dist, yaw_deg, pitch_deg):
    y, p = math.radians(yaw_deg), math.radians(pitch_deg)
    return target + Vector((math.sin(y) * math.cos(p), math.cos(y) * math.cos(p), math.sin(p))) * dist


def ensure_camera(name='_pv_cam', fov_deg=50.0):
    scene = bpy.context.scene
    cam = bpy.data.objects.get(name)
    if cam is None:
        data = bpy.data.cameras.new(name)
        cam = bpy.data.objects.new(name, data)
        scene.collection.objects.link(cam)
    cam.data.sensor_fit = 'VERTICAL'
    cam.data.lens_unit = 'FOV'
    cam.data.angle = math.radians(fov_deg)
    cam.data.clip_start = 0.01
    cam.data.clip_end = 50.0
    scene.camera = cam
    return cam


def aim(cam, eye, target):
    cam.location = eye
    d = target - eye
    cam.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()


def setup_render(engine='EEVEE', res=(1280, 720), transparent=False):
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = res
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.film_transparent = transparent
    if engine == 'WORKBENCH':
        scene.render.engine = 'BLENDER_WORKBENCH'
        sh = scene.display.shading
        sh.light = 'STUDIO'
        sh.color_type = 'TEXTURE'
        sh.show_cavity = False
        sh.show_shadows = False
        scene.display.render_aa = '8'
    else:
        try:
            scene.render.engine = 'BLENDER_EEVEE'
        except TypeError:
            scene.render.engine = 'BLENDER_EEVEE_NEXT'
        ee = scene.eevee
        for attr, val in (('taa_render_samples', 32), ('use_gtao', True), ('use_shadows', True),
                          ('use_raytracing', False)):
            if hasattr(ee, attr):
                try:
                    setattr(ee, attr, val)
                except Exception:
                    pass
        scene.view_settings.view_transform = 'AgX' if 'AgX' in [
            i.identifier for i in bpy.types.ColorManagedViewSettings.bl_rna.properties['view_transform'].enum_items
        ] else 'Standard'
        setup_lights()


def setup_lights():
    """Neutral studio: dark grey world + key / fill / rim suns (only created once)."""
    scene = bpy.context.scene
    world = bpy.data.worlds.get('_pv_world') or bpy.data.worlds.new('_pv_world')
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == 'BACKGROUND')
    bg.inputs[0].default_value = (0.045, 0.047, 0.055, 1.0)
    bg.inputs[1].default_value = 1.0
    scene.world = world
    for name, rot, energy in (('_pv_key', (math.radians(50), 0, math.radians(-35)), 3.2),
                              ('_pv_fill', (math.radians(65), 0, math.radians(140)), 1.4),
                              ('_pv_rim', (math.radians(110), 0, math.radians(185)), 2.0),
                              ('_pv_under', (math.radians(160), 0, math.radians(30)), 0.6)):
        ob = bpy.data.objects.get(name)
        if ob is None:
            ld = bpy.data.lights.new(name, 'SUN')
            ob = bpy.data.objects.new(name, ld)
            scene.collection.objects.link(ob)
        ob.data.energy = energy
        ob.data.angle = math.radians(8)
        ob.rotation_euler = rot


def render_to(path):
    scene = bpy.context.scene
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def eval_frame_max(action, bone, arm=None):
    """Frame (int) of an action with the largest anatomical angle of `bone`."""
    arm = arm or rig()
    arm.animation_data_create()
    arm.animation_data.action = action
    s, e = int(action.frame_range[0]), int(action.frame_range[1])
    best, best_f = -1e9, s
    for f in range(s, e + 1):
        bpy.context.scene.frame_set(f)
        a = read_anat(bone, arm)
        if a > best:
            best, best_f = a, f
    return best_f, best


# --------------------------------------------------------------------------- v7 plate followers

PLATE_PREFIXES = ('Hip_Plate_',)


def hip_axes_world(side, arm=None):
    """Rest world axes (unit) of Hip_Flex / Hip_Abd / Hip_Rot of one side (their rig_axis column) and the pivot."""
    arm = arm or rig()
    out = {}
    for key, (axis, _) in HIP_AXES.items():
        b = arm.data.bones[f'{key}.{side}']
        m = arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()
        out[key] = (m.col[AXIS_INDEX[axis]]).normalized()
    pivot = arm.matrix_world @ arm.data.bones[f'Hip_Flex.{side}'].head_local
    return out, pivot


def plate_delta(side, k_flex, k_abd, k_rot, flex, abd, rot, arm=None):
    """World rotation (Quaternion) of a plate follower = R_flex(k f) R_abd(k a) R_rot(k r) about the REST hip axes,
    pose angles (= anatomical x anat_sign) in degrees. This is the rule the JSON hip_plates_v7 describes."""
    axes, _ = hip_axes_world(side, arm)
    q = Quaternion()
    for key, k, deg in (('Hip_Flex', k_flex, flex), ('Hip_Abd', k_abd, abd), ('Hip_Rot', k_rot, rot)):
        sign = HIP_AXES[key][1]
        q = q @ Quaternion(axes[key], math.radians(k * deg * sign))
    return q


def spin_quat(k_spin, flex_anat_deg):
    """Local pose of a motor spin bone (v7.2 Hip_Motor.<s>): about its own Y (= the rest flex axis) by
    k_spin x the flex POSE angle (anatomical x anat_sign)."""
    return Quaternion((0.0, 1.0, 0.0), math.radians(k_spin * flex_anat_deg * HIP_AXES['Hip_Flex'][1]))


def apply_followers(arm=None):
    """Sets every plate follower bone (custom props follow_of / k_flex / k_abd / k_rot) and every motor spin bone
    (spin_of / k_spin) from the current hip pose."""
    arm = arm or rig()
    for pb in arm.pose.bones:
        if 'k_spin' in pb.bone:
            side = pb.name.rsplit('.', 1)[1]
            pb.rotation_mode = 'QUATERNION'
            pb.rotation_quaternion = spin_quat(pb.bone['k_spin'], read_anat(f'Hip_Flex.{side}', arm))
            continue
        if not pb.name.startswith(PLATE_PREFIXES) or 'k_flex' not in pb.bone:
            continue
        side = pb.name.rsplit('.', 1)[1]
        f = read_anat(f'Hip_Flex.{side}', arm)
        a = read_anat(f'Hip_Abd.{side}', arm)
        r = read_anat(f'Hip_Rot.{side}', arm)
        b = pb.bone
        dq = plate_delta(side, b['k_flex'], b['k_abd'], b['k_rot'], f, a, r, arm)
        clamp = b.get('clamp_deg', 0.0)
        if clamp:
            ang = dq.angle
            if math.degrees(ang) > clamp:
                dq = Quaternion(dq.axis, math.radians(clamp))
        rest = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).to_quaternion()
        pb.rotation_mode = 'QUATERNION'
        pb.rotation_quaternion = rest.inverted() @ dq @ rest
