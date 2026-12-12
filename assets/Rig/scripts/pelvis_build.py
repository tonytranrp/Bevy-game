"""v7 pelvis build, step 1: split, bones, rigid legs, caps, thigh pouch (headless Blender 5.3):

    blender -b Sentinel_Rig.blend --python pelvis_build.py -- ZONES.npz OUT.blend [POUCH_SHIFT_M]

- Body_Torso is split by whole faces along the zone borders (pelvis_zones.py + pelvis_refine.py; borders on the
  groove bottoms) into: Body_Torso (upper torso, bone Root, unchanged parent), Pelvis_Belt (belt strap, buckles,
  hanger plates, pouch stumps; bone Pelvis), Pelvis_Centre (crotch plate, crotch bridge, lumbar plate, spine channel
  and tailbone; bone Pelvis), <Side>_Hip_Plate_Side (thigh-top band + front strips; bone Hip_Plate_Side.<s>) and
  <Side>_Hip_Plate_Back (butt plates; bone Hip_Plate_Back.<s>). No vertex moves (faces are only distributed).
- The planar cut caps that stop being interfaces are deleted: torso leg caps (C0), cuff top caps (01_Hip on C0),
  belt pouch attachment caps on both sides (torso + pouch). Behind them: the hip ball / socket and the fills.
- New bones Hip_Plate_Side.<s>, Hip_Plate_Back.<s>: children of Pelvis, rest = Hip_Flex.<s> (head on the hip
  pivot, same axes), props follow_of / k_flex / k_abd / k_rot / clamp_deg (rule: pelvis_common.plate_delta).
- 01_Hip, 02_Thigh, Thigh_Strap become rigid on Hip_Rot.<s> (the v6 Pelvis -> Hip_Half -> Hip_Rot band is removed;
  Hip_Half bones stay, unweighted, still keyed for the game's helper rule).
- Right_Thigh_Pouch moves down along the thigh axis (C1 normal) by POUCH_SHIFT_M (default 0.045 m).
"""

import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
ZNPZ, OUT = ARGS[0], ARGS[1]
POUCH_SHIFT = float(ARGS[2]) if len(ARGS) > 2 else 0.045
ZONES = ['TORSO', 'BELT', 'CENTRE', 'L_BACK', 'L_SIDE', 'R_BACK', 'R_SIDE', 'CAP_LEG_L', 'CAP_LEG_R', 'CAP_POUCH']
PIECES = {  # zone -> (object name, bone)
    'BELT': ('Pelvis_Belt', 'Pelvis'),
    'CENTRE': ('Pelvis_Centre', 'Pelvis'),
    'L_SIDE': ('Left_Hip_Plate_Side', 'Hip_Plate_Side.L'),
    'L_BACK': ('Left_Hip_Plate_Back', 'Hip_Plate_Back.L'),
    'R_SIDE': ('Right_Hip_Plate_Side', 'Hip_Plate_Side.R'),
    'R_BACK': ('Right_Hip_Plate_Back', 'Hip_Plate_Back.R'),
}
C0 = {'L': ((0.06, 0.0, -0.015), (0.481919, 0.0, -0.876216)), 'R': ((-0.06, 0.0, -0.015), (-0.481919, 0.0, -0.876216))}
C1_R = ((-0.114288, -0.006569, -0.03931), (-0.160021, -0.044006, -0.986132))
POUCH_PLANES = {
    'Belt_Pouch_Left': [((0.165645, -0.003944, 0.13747), (0.914674, -0.0018, 0.404188))],
    'Belt_Pouch_Right': [((-0.164038, -0.048531, 0.127153), (-0.803962, -0.377282, 0.459678)),
                         ((-0.167024, 0.019983, 0.15497), (-0.788854, 0.526769, 0.316581))],
}
K_INIT = (0.5, 0.5, 0.5)


def keep_faces(obj, keep_mask):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.faces.ensure_lookup_table()
    dead = [f for f in bm.faces if not keep_mask[f.index]]
    bmesh.ops.delete(bm, geom=dead, context='FACES')
    loose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=loose, context='VERTS')
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def delete_plane_faces(obj, planes, tol=3e-5):
    mw = obj.matrix_world
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    dead = []
    for f in bm.faces:
        c = mw @ f.calc_center_median()
        n = (mw.to_3x3() @ f.normal).normalized()
        for p0, n0 in planes:
            n0v = Vector(n0).normalized()
            if abs((c - Vector(p0)).dot(n0v)) < tol and abs(n.dot(n0v)) > 0.999:
                dead.append(f)
                break
    bmesh.ops.delete(bm, geom=dead, context='FACES')
    loose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=loose, context='VERTS')
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    return len(dead)


def parent_to_bone(obj, arm, bone):
    mw = obj.matrix_world.copy()
    obj.parent = arm
    obj.parent_type = 'BONE'
    obj.parent_bone = bone
    bpy.context.view_layer.update()
    obj.matrix_world = mw


def make_bones(arm):
    bpy.context.view_layer.objects.active = arm
    arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    eb = arm.data.edit_bones
    for s in 'LR':
        src = eb[f'Hip_Flex.{s}']
        for kind in ('Side', 'Back'):
            name = f'Hip_Plate_{kind}.{s}'
            b = eb.get(name) or eb.new(name)
            b.head, b.tail, b.roll = src.head.copy(), src.tail.copy(), src.roll
            b.parent = eb['Pelvis']
            b.use_connect = False
            b.use_deform = True
    bpy.ops.object.mode_set(mode='OBJECT')
    for s in 'LR':
        for kind in ('Side', 'Back'):
            b = arm.data.bones[f'Hip_Plate_{kind}.{s}']
            b['follow_of'] = f'Hip_Flex.{s},Hip_Abd.{s},Hip_Rot.{s}'
            b['k_flex'], b['k_abd'], b['k_rot'] = K_INIT
            b['clamp_deg'] = 0.0
            b['rule'] = 'world delta = R_flexaxis(k_flex*flex) R_abdaxis(k_abd*abd) R_rotaxis(k_rot*rot), rest axes'
            pb = arm.pose.bones[b.name]
            pb.rotation_mode = 'QUATERNION'


def rigidify(obj, bone):
    me = obj.data
    for g in list(obj.vertex_groups):
        obj.vertex_groups.remove(g)
    g = obj.vertex_groups.new(name=bone)
    g.add(list(range(len(me.vertices))), 1.0, 'REPLACE')


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    zone = np.load(ZNPZ)['zone']
    torso = bpy.data.objects['Body_Torso']
    assert len(zone) == len(torso.data.polygons), 'zone array does not match Body_Torso'
    make_bones(arm)
    coll = torso.users_collection[0]
    report = {}
    for zname, (oname, bone) in PIECES.items():
        old = bpy.data.objects.get(oname)
        if old:
            bpy.data.objects.remove(old)
        ob = torso.copy()
        ob.data = torso.data.copy()
        ob.data.name = oname
        ob.name = oname
        coll.objects.link(ob)
        keep_faces(ob, zone == ZONES.index(zname))
        parent_to_bone(ob, arm, bone)
        report[oname] = len(ob.data.polygons)
    keep_faces(torso, zone == ZONES.index('TORSO'))
    report['Body_Torso'] = len(torso.data.polygons)
    for s, side in (('L', 'Left'), ('R', 'Right')):
        cuff = bpy.data.objects[f'{side}_01_Hip']
        report[f'{side}_01_Hip caps deleted'] = delete_plane_faces(cuff, [C0[s]])
        for part in ('01_Hip', '02_Thigh', 'Thigh_Strap'):
            rigidify(bpy.data.objects[f'{side}_{part}'], f'Hip_Rot.{s}')
    for pname, planes in POUCH_PLANES.items():
        report[f'{pname} caps deleted'] = delete_plane_faces(bpy.data.objects[pname], planes)
    # right thigh pouch: down along the thigh axis
    pouch = bpy.data.objects['Right_Thigh_Pouch']
    n = Vector(C1_R[1]).normalized()
    local = pouch.matrix_world.inverted().to_3x3() @ (n * POUCH_SHIFT)
    for v in pouch.data.vertices:
        v.co += local
    pouch.data.update()
    report['Right_Thigh_Pouch shift_m'] = POUCH_SHIFT
    for k, v in report.items():
        print('BUILD', k, v)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('BUILD SAVED', OUT)


main()
