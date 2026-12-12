"""Vertex check of the exported glb against the blend (headless Blender 5.3, two runs):

    blender -b Sentinel_Rig.blend --python pelvis_glb_verts.py -- dump OUT.npz
    blender -b --factory-startup --python pelvis_glb_verts.py -- compare Sentinel_Rig.glb OUT.npz

Poses: rest, Loco_Walk frame 6 (mid-stride), Leg_Cycle_Crouch frame 9 (deepest). Objects: every v7 object plus the
cuffs / thighs. Per object and pose: the largest distance from a glb vertex to the nearest blend vertex and back
(symmetric, KD-tree; vertex order differs after the glTF split). Units: metres, Blender space.
"""

import os
import sys

import bpy
import numpy as np
from mathutils.kdtree import KDTree

ARGS = sys.argv[sys.argv.index('--') + 1:]
POSES = [('rest', None, 0), ('walk', 'Loco_Walk', 6), ('crouch', 'Leg_Cycle_Crouch', 9)]


def wanted(name):
    return ('Hip_Plate' in name or 'Hip_Motor' in name or name.startswith('Pelvis_') or name.endswith(
        ('_Fill', '_Hip_Liner', '_Skin', '_Hip_Cap', '_Hip_Ball')) or name in ('Left_01_Hip', 'Right_01_Hip', 'Left_02_Thigh', 'Right_02_Thigh',
                                            'Body_Torso', 'Right_Thigh_Pouch'))


def armature():
    return next(o for o in bpy.context.scene.objects if o.type == 'ARMATURE')


def set_pose(arm, action, frame):
    if arm.animation_data is None:
        arm.animation_data_create()
    for pb in arm.pose.bones:
        pb.location = (0, 0, 0)
        pb.rotation_quaternion = (1, 0, 0, 0)
        pb.rotation_euler = (0, 0, 0)
        pb.scale = (1, 1, 1)
    if arm.animation_data.nla_tracks:
        for t in arm.animation_data.nla_tracks:
            t.mute = True
    arm.animation_data.action = bpy.data.actions[action] if action else None
    if action and arm.animation_data.action and len(arm.animation_data.action.slots):
        try:
            arm.animation_data.action_slot = arm.animation_data.action.slots[0]
        except Exception:
            pass
    bpy.context.scene.frame_set(frame)
    bpy.context.view_layer.update()


def world_verts(ob):
    dg = bpy.context.evaluated_depsgraph_get()
    ev = ob.evaluated_get(dg)
    me = ev.to_mesh()
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get('co', co)
    ev.to_mesh_clear()
    mw = np.array(ob.matrix_world)
    co = co.reshape(-1, 3)
    return co @ mw[:3, :3].T + mw[:3, 3]


def dump(out):
    arm = armature()
    data = {}
    for pose, action, frame in POSES:
        set_pose(arm, action, frame)
        for ob in bpy.context.scene.objects:
            if ob.type == 'MESH' and wanted(ob.name) and ob.visible_get():
                data[f'{pose}|{ob.name}'] = world_verts(ob)
    np.savez_compressed(out, **data)
    print('GLBV dumped', len(data))


def compare(glb, ref):
    bpy.ops.import_scene.gltf(filepath=glb)
    ref = np.load(ref)
    arm = armature()
    worst = 0.0
    for pose, action, frame in POSES:
        set_pose(arm, action, frame)
        for key in ref.files:
            p, name = key.split('|', 1)
            if p != pose:
                continue
            ob = bpy.data.objects.get(name)
            if ob is None:
                print('GLBV missing', name)
                continue
            a = world_verts(ob)
            b = ref[key]
            kd = KDTree(len(b))
            for i, v in enumerate(b):
                kd.insert(v, i)
            kd.balance()
            d1 = max(kd.find(v)[2] for v in a[:: max(1, len(a) // 4000)])
            kd2 = KDTree(len(a))
            for i, v in enumerate(a):
                kd2.insert(v, i)
            kd2.balance()
            d2 = max(kd2.find(v)[2] for v in b[:: max(1, len(b) // 4000)])
            d = max(d1, d2)
            worst = max(worst, d)
            if d > 1e-6:
                print('GLBV', pose, name, 'err', d)
    print('GLBV worst error m', worst)


if ARGS[0] == 'dump':
    dump(ARGS[1])
else:
    compare(ARGS[1], ARGS[2])
