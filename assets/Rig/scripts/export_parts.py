"""Exports the leg-only and arm-only glbs from `Sentinel_Rig.blend` (headless; Blender 5.3, glTF I/O 5.3.x):

    blender -b assets/Rig/Sentinel_Rig.blend --python assets/Rig/scripts/export_parts.py

Same settings as export_rig.py, but only the armature + one part set:
- `Sentinel_Leg_<Side>.glb`: the visible meshes of collection Legs_<Side> plus that side's v7 pelvis parts (hip plates,
  their fills / skins, cuff cap, motor stator / rotor / bezel, window fills); skinned + bone-parented; deform bones.
- `Sentinel_Arm_<Side>.glb`: the visible meshes of collection Arms_<Side> (rigid, bone-parented); every bone (the arm
  parts hang on non-deform bones).
Every action is exported with each file (as before). Run dedupe_glb.py on each file afterwards.
"""

import os

import bpy

RIG = os.path.dirname(bpy.data.filepath)
V7_KEYS = ('Hip_Plate', 'Hip_Motor', '01_Hip_Cap', 'Window_Fill', '01_Hip_Fill')


def reset_pose(arm):
    if arm.animation_data:
        arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.rotation_euler = (0.0, 0.0, 0.0)
        pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        pb.location = (0.0, 0.0, 0.0)
        pb.scale = (1.0, 1.0, 1.0)


def export(path, objs, deform_only):
    arm = bpy.data.objects['Sentinel_Rig']
    bpy.ops.object.select_all(action='DESELECT')
    arm.select_set(True)
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.export_scene.gltf(
        filepath=path, export_format='GLB', use_selection=True, export_yup=True, export_apply=False,
        export_animations=True, export_animation_mode='ACTIONS', export_force_sampling=True, export_frame_step=1,
        export_def_bones=deform_only, export_skins=True, export_all_influences=False, export_morph=False,
        export_cameras=False, export_lights=False)
    print('EXPORTED', path, len(objs), 'meshes', os.path.getsize(path))


def main():
    arm = bpy.data.objects['Sentinel_Rig']
    reset_pose(arm)
    bpy.context.view_layer.update()
    vis = [o for o in bpy.context.view_layer.objects if o.type == 'MESH' and o.visible_get() and not o.hide_render]
    for side in ('Left', 'Right'):
        legs = set(bpy.data.collections[f'Legs_{side}'].all_objects)
        objs = [o for o in vis if o in legs or (o.name.startswith(side + '_') and any(k in o.name for k in V7_KEYS))]
        export(os.path.join(RIG, 'export', f'Sentinel_Leg_{side}.glb'), objs, True)
        arms = set(bpy.data.collections[f'Arms_{side}'].all_objects)
        export(os.path.join(RIG, 'export', f'Sentinel_Arm_{side}.glb'), [o for o in vis if o in arms], False)


main()
