"""Renders contact sheets of locomotion cycles from the game camera distance (headless, Workbench, fast):

    blender -b assets/Rig/Sentinel_Rig.blend --python assets/Rig/scripts/render_cycles.py -- OUT_DIR CLIP [CLIP ...]

Per clip and view (side, back three-quarter at 3.5 m / 1.6 m up like the GAME camera of the rig README), every key
of the loop is rendered at 480 x 540 into OUT_DIR/<clip>_<view>_<key>.png (montage them afterwards). The ground
is a grid plane at the rest sole height, so sinking feet and floating soles show.
"""

import math
import os
import sys

import bpy
from mathutils import Vector

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, CLIPS = ARGS[0], ARGS[1:]
os.makedirs(OUT, exist_ok=True)
scene = bpy.context.scene
arm = bpy.data.objects['Sentinel_Rig']
SOLE_Z = -0.9514

for o in list(scene.objects):
    if o.name.startswith('_rc_'):
        bpy.data.objects.remove(o, do_unlink=True)
bpy.ops.mesh.primitive_plane_add(size=6.0, location=(0.0, 0.0, SOLE_Z))
ground = bpy.context.active_object
ground.name = '_rc_ground'
cam_data = bpy.data.cameras.new('_rc_cam')
cam_data.lens_unit = 'FOV'
cam_data.angle = math.radians(50.0)
cam = bpy.data.objects.new('_rc_cam', cam_data)
scene.collection.objects.link(cam)
scene.camera = cam
scene.render.engine = 'BLENDER_WORKBENCH'
scene.display.shading.light = 'STUDIO'
scene.display.shading.color_type = 'MATERIAL'
scene.display.shading.show_shadows = True
scene.display.shading.show_cavity = True
scene.render.resolution_x = 480
scene.render.resolution_y = 540
scene.render.film_transparent = False
scene.render.image_settings.file_format = 'PNG'

VIEWS = {
    # Character faces -Y; left = +X. Side: from the character's left; back3q: behind-right, game camera height.
    'side': (Vector((3.5, 0.0, 0.65)), Vector((0.0, 0.0, -0.1))),
    'back3q': (Vector((-1.75, 3.0, 0.65)), Vector((0.0, 0.0, -0.1))),
}


def aim(obj, eye, target):
    obj.location = eye
    direction = target - eye
    obj.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()


arm.animation_data_create()
for clip in CLIPS:
    action = bpy.data.actions[clip]
    arm.animation_data.action = action
    start, end = int(action.frame_range[0]), int(action.frame_range[1])
    for view, (eye, target) in VIEWS.items():
        aim(cam, eye, target)
        for frame in range(start, end):
            scene.frame_set(frame)
            scene.render.filepath = os.path.join(OUT, f'{clip}_{view}_{frame - start:02d}.png')
            bpy.ops.render.render(write_still=True)
    print('RENDERED', clip, end - start, 'keys')
arm.animation_data.action = None
