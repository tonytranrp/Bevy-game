"""v7.2 HYBRID attempt (COORD round 3): plates rigid inside, SKINNED borders, no cut gaps (headless Blender 5.3):

    blender -b <v6 blend> --python pelvis_hybrid.py -- ZONES.npz OUT.blend K.json [BAND_M]

On the v6 file (pelvis unsplit): Body_Torso keeps the upper torso (Root); the pelvis zones become ONE skinned
object `Pelvis_Armour` (no cut between plates, so no gap, no wall, no shell). Weights are a smooth zone field:
for every vertex and zone Z, raw_Z = 1 - smoothstep(d_Z / BAND) with d_Z the distance to the nearest vertex of
zone Z (0 inside Z), top 4 normalised. Zones -> bones: TORSO Root, BELT / CENTRE Pelvis, L/R SIDE
Hip_Plate_Side.<s>, L/R BACK Hip_Plate_Back.<s> (hinged at the plate's top edge), the cuffs (01_Hip) and thighs
(02_Thigh) Hip_Rot.<s> - the cuffs take part in the same field, so the leg-opening rim stays closed (the old v6
deform band replaced by plate-sized fields). The planar caps stay (weighted by the field).
"""

import json
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
ZNPZ, OUT, KJSON = ARGS[0], ARGS[1], ARGS[2]
BAND = float(ARGS[3]) if len(ARGS) > 3 else 0.025
ZONES = ['TORSO', 'BELT', 'CENTRE', 'L_BACK', 'L_SIDE', 'R_BACK', 'R_SIDE', 'CAP_LEG_L', 'CAP_LEG_R', 'CAP_POUCH']
ZBONE = {'TORSO': 'Root', 'BELT': 'Pelvis', 'CENTRE': 'Pelvis', 'L_BACK': 'Hip_Plate_Back.L', 'L_SIDE': 'Hip_Plate_Side.L',
         'R_BACK': 'Hip_Plate_Back.R', 'R_SIDE': 'Hip_Plate_Side.R', 'CUFF_L': 'Hip_Rot.L', 'CUFF_R': 'Hip_Rot.R'}


def smoothstep(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def keep_faces(obj, mask):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if not mask[f.index]], context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(obj.data)
    bm.free()


def world_verts(obj):
    mw = obj.matrix_world
    return np.array([tuple(mw @ v.co) for v in obj.data.vertices])


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    zone = np.load(ZNPZ)['zone']
    torso = bpy.data.objects['Body_Torso']
    # zone point sets (world) from the torso faces, before splitting
    me = torso.data
    mw = torso.matrix_world
    pts = {z: [] for z in ZONES}
    for p in me.polygons:
        z = ZONES[zone[p.index]]
        for vi in p.vertices:
            pts[z].append(tuple(mw @ me.vertices[vi].co))
    # split: Pelvis_Armour = every non-TORSO face
    arm_ob = torso.copy()
    arm_ob.data = torso.data.copy()
    arm_ob.name = arm_ob.data.name = 'Pelvis_Armour'
    torso.users_collection[0].objects.link(arm_ob)
    keep_faces(arm_ob, zone != 0)
    keep_faces(torso, zone == 0)
    wmat = arm_ob.matrix_world.copy()
    arm_ob.parent = arm
    arm_ob.parent_type = 'OBJECT'
    bpy.context.view_layer.update()
    arm_ob.matrix_world = wmat
    mod = arm_ob.modifiers.new('Armature', 'ARMATURE')
    mod.object = arm
    # bones (rest = Hip_Flex), back plates hinged at their top edge
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode='EDIT')
    eb = arm.data.edit_bones
    for s in 'LR':
        src = eb[f'Hip_Flex.{s}']
        for kind in ('Side', 'Back'):
            b = eb.new(f'Hip_Plate_{kind}.{s}')
            b.head, b.tail, b.roll = src.head.copy(), src.tail.copy(), src.roll
            b.parent = eb['Pelvis']
            b.use_deform = True
            if kind == 'Back':
                back = np.array(pts[f'{s}_BACK'])
                zmax = back[:, 2].max()
                hinge = back[back[:, 2] > zmax - 0.012].mean(axis=0)
                d = b.tail - b.head
                b.head = Vector(hinge)
                b.tail = b.head + d
    bpy.ops.object.mode_set(mode='OBJECT')
    K = json.load(open(KJSON))
    for s in 'LR':
        for kind in ('Side', 'Back'):
            bb = arm.data.bones[f'Hip_Plate_{kind}.{s}']
            bb['follow_of'] = f'Hip_Flex.{s},Hip_Abd.{s},Hip_Rot.{s}'
            bb['k_flex'], bb['k_abd'], bb['k_rot'] = K[f'Hip_Plate_{kind}']
            bb['clamp_deg'] = 0.0
            arm.pose.bones[bb.name].rotation_mode = 'QUATERNION'
    # leg zones
    for s, side in (('L', 'Left'), ('R', 'Right')):
        pts[f'CUFF_{s}'] = [tuple(p) for p in world_verts(bpy.data.objects[f'{side}_01_Hip'])] + \
                           [tuple(p) for p in world_verts(bpy.data.objects[f'{side}_02_Thigh'])]
    trees = {}
    for z, p in pts.items():
        if z.startswith('CAP') or not p:
            continue
        kd = KDTree(len(p))
        for i, q in enumerate(p):
            kd.insert(q, i)
        kd.balance()
        trees[z] = kd
    report = {}
    targets = [arm_ob] + [bpy.data.objects[f'{side}_{part}'] for side in ('Left', 'Right')
                          for part in ('01_Hip', '02_Thigh')]
    for ob in targets:
        wv = world_verts(ob)
        names = list(trees)
        d = np.array([[trees[z].find(tuple(p))[2] for z in names] for p in wv])
        raw = 1.0 - smoothstep(d / BAND)
        bones = {}
        for v_i in range(len(wv)):
            row = raw[v_i]
            agg = {}
            for zi, w in enumerate(row):
                if w > 1e-4:
                    agg[ZBONE[names[zi]]] = agg.get(ZBONE[names[zi]], 0.0) + w
            top = sorted(agg.items(), key=lambda kv: -kv[1])[:4]
            tot = sum(w for _, w in top) or 1.0
            for bname, w in top:
                bones.setdefault(bname, []).append((v_i, w / tot))
        for g in list(ob.vertex_groups):
            ob.vertex_groups.remove(g)
        for bname, lst in bones.items():
            g = ob.vertex_groups.new(name=bname)
            for v_i, w in lst:
                g.add([v_i], w, 'REPLACE')
        multi = sum(1 for v_i in range(len(wv)) if (raw[v_i] > 1e-4).sum() > 1)
        report[ob.name] = (len(wv), multi, sorted(bones))
    for k, v in report.items():
        print('HYBRID', k, v)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('HYBRID SAVED', OUT)


main()
