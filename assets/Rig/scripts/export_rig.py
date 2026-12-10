"""Exports `export/Sentinel_Rig.glb` from `Sentinel_Rig.blend` (headless; Blender 5.3, glTF I/O 5.3.x):

    blender -b assets/Rig/Sentinel_Rig.blend --python assets/Rig/scripts/export_rig.py -- [OUT.glb]

Settings (the ones the earlier exports used, see README "v6 legs"): GLB, every visible object, every action
(ACTIONS mode, sampled at every frame), one skin with every bone (deform-only would drop the non-deform arm bones the
rigid arm parts hang on), at most 4 influences, no morph targets, Y-up.
"""

import os
import sys

import bpy

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = ARGS[0] if ARGS else os.path.join(os.path.dirname(bpy.data.filepath), 'export', 'Sentinel_Rig.glb')

arm = bpy.data.objects['Sentinel_Rig']
if arm.animation_data:
    arm.animation_data.action = None
for pb in arm.pose.bones:
    pb.rotation_euler = (0.0, 0.0, 0.0)
    pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
    pb.location = (0.0, 0.0, 0.0)
    pb.scale = (1.0, 1.0, 1.0)
bpy.context.view_layer.update()

bpy.ops.export_scene.gltf(
    filepath=OUT,
    export_format='GLB',
    use_visible=True,
    export_yup=True,
    export_apply=False,
    export_animations=True,
    export_animation_mode='ACTIONS',
    export_force_sampling=True,
    export_frame_step=1,
    export_def_bones=False,
    export_skins=True,
    export_all_influences=False,
    export_morph=False,
    export_cameras=False,
    export_lights=False,
)
print('EXPORTED', OUT, os.path.getsize(OUT))
