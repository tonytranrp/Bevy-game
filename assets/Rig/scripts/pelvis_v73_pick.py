"""Which object / material / face is under a pixel of a round-4 ladder picture (Blender 5.3; headless or the live
Blender via runpy). Re-creates the camera of `pelvis_v73_renders.py` for an image name and casts rays through the
given pixels (1280 x 720), every visible mesh, evaluated (posed) geometry.

    blender -b BLEND --python pelvis_v73_pick.py -- IMAGE_NAME X,Y [X,Y ...]

IMAGE_NAME like `sideR_rest_right_2x`, `CLOSE_f60_back`, `GAME_f60_y045` (pose names as in pelvis_v73_renders).
Prints `PICK x,y object material face distance_m` per pixel (`none` = background).
"""

import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402
import pelvis_v73_renders as R  # noqa: E402  (only its tables: guarded by its own argv parsing)


def camera_for(name, arm):
    parts = name.split('_')
    head = lambda: arm.matrix_world @ arm.pose.bones['Pelvis'].head  # noqa: E731
    if parts[0] == 'GAME':
        pose, yaw = '_'.join(parts[1:-1]), int(parts[-1][1:])
        R.set_pose(arm, pose)
        return pc.view_eye(pc.GAME_TARGET, pc.GAME_DIST, yaw, 9.73), pc.GAME_TARGET, 50.0
    if parts[0] == 'CLOSE':
        pose, view = '_'.join(parts[1:-1]), parts[-1]
        R.set_pose(arm, pose)
        yaw, pitch = R.CLOSE_VIEWS[view]
        return pc.view_eye(head(), 1.4, yaw, pitch), head(), 30.0
    spot, pose, view, z = parts[0], '_'.join(parts[1:-2]), parts[-2], int(parts[-1].rstrip('x'))
    R.set_pose(arm, pose)
    off, dirs = R.SPOTS[spot]
    tgt = head() + off
    yaw, pitch = dirs[view]
    return pc.view_eye(tgt, 1.4, yaw, pitch), tgt, 30.0 / z


def pick(name, pixels, w=1280, h=720):
    arm = pc.rig()
    eye, tgt, fov = camera_for(name, arm)
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    fwd = (tgt - eye).normalized()
    right = fwd.cross(Vector((0, 0, 1))).normalized()
    up = right.cross(fwd)
    f = 1.0 / math.tan(math.radians(fov) / 2.0)
    out = []
    arms = R.arm_objects()
    for px, py in pixels:
        dx = (px + 0.5 - w / 2) / (h / 2) / f
        dy = -(py + 0.5 - h / 2) / (h / 2) / f
        d = (fwd + dx * right + dy * up).normalized()
        best = None
        for ob in bpy.context.view_layer.objects:
            if ob.type != 'MESH' or not ob.visible_get() or ob.hide_render or ob.name.startswith('_'):
                continue
            if not name.startswith('GAME') and ob.name in arms:
                continue
            ev = ob.evaluated_get(dg)
            mw = ob.matrix_world
            inv = mw.inverted()
            o_l = inv @ eye
            d_l = (inv.to_3x3() @ d).normalized()
            ok, loc, nrm, idx = ev.ray_cast(o_l, d_l)
            if ok:
                dist = (mw @ loc - eye).length
                if best is None or dist < best[3]:
                    me = ev.data
                    mi = me.polygons[idx].material_index if idx < len(me.polygons) else 0
                    mat = ev.material_slots[mi].material.name if len(ev.material_slots) > mi and ev.material_slots[mi].material else None
                    best = (ob.name, mat, idx, dist)
        out.append(((px, py), best))
        print('PICK', f'{px},{py}', *(best if best else ('none',)), flush=True)
    return out


if __name__ == '__main__' and '--' in sys.argv:
    a = sys.argv[sys.argv.index('--') + 1:]
    pick(a[0], [tuple(int(v) for v in s.split(',')) for s in a[1:]])
