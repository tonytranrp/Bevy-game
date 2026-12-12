"""v7 pelvis build, step 4: hip actuators (Meshy model) and the cuff windows (headless Blender 5.3):

    blender -b IN.blend --python pelvis_motor.py -- OUT.blend MOTOR.glb [TRIS_PER_SIDE]

- MOTOR.glb (the Meshy actuator) is imported as data, its drum axis found by PCA (thinnest direction), the front
  (hub side) by the axial position of the central vertices, its outer radius scaled to R_STATOR. Decimated to
  TRIS_PER_SIDE (default 18000) and split radially: faces inside R_ROTOR in the front 9 mm = the ROTOR (spins on
  Hip_Flex.<s>: the flex rotation is exactly about the drum axis), everything else = the STATOR (bone Pelvis).
- Per side the drum axis is put on the measured hip flex axis (Hip_Flex bone X axis through the pivot), its front
  face RECESS below the cuff's outer surface where the axis leaves it (ray cast). The right side is the left motor
  mirrored in X (same model, so both match).
- The cuff (01_Hip, 02_Thigh) gets a round window around the axis: whole faces with centroid closer than R_WINDOW
  to the axis line on the outer side are removed, the window rim gets a 12 mm wall straight inward (UVs on a dark
  strip of the fill atlas), on the cuff's bone.
"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT, MOTOR = ARGS[0], ARGS[1]
TRIS = int(ARGS[2]) if len(ARGS) > 2 else 18000
R_STATOR = 0.035
R_ROTOR = 0.0255
ROTOR_DEPTH = 0.009
R_WINDOW = 0.0365
RECESS = 0.004
WALL = 0.042  # max socket cup depth behind the window
SOCKET_CLEAR = 0.0665  # the cup bottom stays outside the v5 hip socket sphere (r 62 mm about the pivot)


def import_motor():
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=MOTOR)
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == 'MESH']
    bm = bmesh.new()
    mats = []
    for o in meshes:
        me = o.data.copy()
        me.transform(o.matrix_world)
        for m in me.materials:
            if m and m not in mats:
                mats.append(m)
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
    for o in new:
        bpy.data.objects.remove(o, do_unlink=True)
    me = bpy.data.meshes.new('_motor_src')
    bm.to_mesh(me)
    bm.free()
    for m in mats:
        me.materials.append(m)
    return me, mats


def frame_of(me):
    co = np.array([v.co for v in me.vertices])
    c = co.mean(axis=0)
    u, s, vt = np.linalg.svd(co - c, full_matrices=False)
    axis = vt[2]
    # centre: midpoint of the in-plane extent (robust to the cable ports: use median of extremes)
    e1, e2 = vt[0], vt[1]
    p1, p2 = (co - c) @ e1, (co - c) @ e2
    c = c + e1 * (np.percentile(p1, 1) + np.percentile(p1, 99)) / 2 + e2 * (np.percentile(p2, 1) + np.percentile(p2, 99)) / 2
    rel = co - c
    ax = rel @ axis
    rad = np.linalg.norm(rel - np.outer(ax, axis), axis=1)
    rmax = np.percentile(rad, 98)
    central = rad < 0.25 * rmax
    # hub side = where the central vertices reach farther along the axis
    if ax[central].max() + ax[central].min() < 0:
        axis = -axis
        ax = -ax
    front = np.percentile(ax[central], 99.5)
    return c, axis, e1, rmax, front


def decimate(me, target):
    ob = bpy.data.objects.new('_dec', me)
    bpy.context.scene.collection.objects.link(ob)
    ntri = sum(len(p.vertices) - 2 for p in me.polygons)
    mod = ob.modifiers.new('d', 'DECIMATE')
    mod.ratio = min(1.0, target / max(ntri, 1))
    dg = bpy.context.evaluated_depsgraph_get()
    ev = ob.evaluated_get(dg)
    out = bpy.data.meshes.new_from_object(ev)
    bpy.data.objects.remove(ob)
    return out


def split(me, c, axis, front, scale):
    """-> (rotor_bm, stator_bm) in motor-local frame: origin = front-face centre, +X = axis (outward)."""
    a = Vector(axis)
    ref = Vector((1, 0, 0)) if abs(a.x) < 0.9 else Vector((0, 1, 0))
    e1 = a.cross(ref).normalized()
    e2 = a.cross(e1).normalized()
    # rows: new x = axis, y = e1, z = e2  -> local = R (p - c) * scale, then shift so front = 0
    R = Matrix((a, e1, e2))
    M = Matrix.Translation((-front * scale, 0, 0)) @ Matrix.Diagonal((scale, scale, scale, 1)) @ R.to_4x4() @ \
        Matrix.Translation(-Vector(c))
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.transform(M)
    rot, sta = bmesh.new(), bmesh.new()
    rot_faces = set()
    for f in bm.faces:
        cc = f.calc_center_median()
        r = math.hypot(cc.y, cc.z)
        if r < R_ROTOR and cc.x > -ROTOR_DEPTH:
            rot_faces.add(f.index)
    for target, keep in ((rot, True), (sta, False)):
        tmp = bm.copy()
        tmp.faces.ensure_lookup_table()
        dead = [f for f in tmp.faces if (f.index in rot_faces) != keep]
        bmesh.ops.delete(tmp, geom=dead, context='FACES')
        bmesh.ops.delete(tmp, geom=[v for v in tmp.verts if not v.link_faces], context='VERTS')
        tmeh = bpy.data.meshes.new('_t')
        tmp.to_mesh(tmeh)
        tmp.free()
        target.from_mesh(tmeh)
        bpy.data.meshes.remove(tmeh)
    bm.free()
    return rot, sta


def surface_x(side, pivot, axis):
    """Distance along the outward axis from the pivot to the outer cuff surface (ray cast from outside)."""
    best = None
    for name in (f'{side}_01_Hip', f'{side}_02_Thigh'):
        ob = bpy.data.objects[name]
        me = ob.data
        bvh = BVHTree.FromPolygons([ob.matrix_world @ v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])
        start = pivot + axis * 0.5
        loc, nrm, idx, dist = bvh.ray_cast(start, -axis, 1.0)
        if loc is not None:
            d = (loc - pivot).dot(axis)
            best = d if best is None else max(best, d)
    return best


def cut_window(side, pivot, axis, uv_dark, cup_depth):
    made = []
    depth = {}

    def surface_depth(name):
        return depth[name]
    ob1 = bpy.data.objects[f'{side}_01_Hip']
    me1 = ob1.data
    bvh = BVHTree.FromPolygons([ob1.matrix_world @ v.co for v in me1.vertices], [p.vertices[:] for p in me1.polygons])
    loc, _, _, _ = bvh.ray_cast(pivot + axis * 0.5, -axis, 1.0)
    depth[f'{side}_01_Hip'] = (loc - pivot).dot(axis) if loc is not None else 0.085
    for name in (f'{side}_01_Hip', f'{side}_02_Thigh'):
        ob = bpy.data.objects[name]
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        mw = ob.matrix_world
        dead = []
        for f in bm.faces:
            cc = mw @ f.calc_center_median()
            rel = cc - pivot
            ax = rel.dot(axis)
            r = (rel - axis * ax).length
            if r < R_WINDOW and ax > 0.04:
                dead.append(f)
        if not dead:
            bm.free()
            continue
        border = set()
        for f in dead:
            for e in f.edges:
                if any(g not in dead for g in e.link_faces):
                    border.add(e)
        # wall: border edges of the remaining faces, inward along -axis
        wall = bmesh.new()
        uvl = wall.loops.layers.uv.new('UVMap')
        dead_set = set(dead)
        for e in border:
            f = next(g for g in e.link_faces if g not in dead_set)
            a, b = e.verts
            for lp in f.loops:
                if lp.vert == b and lp.link_loop_next.vert == a:
                    a, b = b, a
                    break
            pa, pb = mw @ a.co, mw @ b.co
            quad = [pb, pa, pa - axis * cup_depth, pb - axis * cup_depth]
            vs = [wall.verts.new(p) for p in quad]
            face = wall.faces.new(vs)
            for i, lp in enumerate(face.loops):
                lp[uvl].uv = (uv_dark[0] + 0.002 * (i in (1, 2)), uv_dark[1] + 0.002 * (i >= 2))
        bmesh.ops.delete(bm, geom=dead, context='FACES')
        loose = [v for v in bm.verts if not v.link_faces]
        bmesh.ops.delete(bm, geom=loose, context='VERTS')
        bm.to_mesh(ob.data)
        bm.free()
        ob.data.update()
        bmesh.ops.remove_doubles(wall, verts=wall.verts, dist=1e-6)
        if name.endswith('01_Hip'):
            # socket cup bottom: a disc at the wall depth, radius = window + 4 mm, facing outward
            ctr = pivot + axis * (surface_depth(name) - cup_depth)
            ref = Vector((0, 0, 1))
            u = ref.cross(axis).normalized()
            v = axis.cross(u).normalized()
            ring = [wall.verts.new(ctr + (u * math.cos(t) + v * math.sin(t)) * (R_WINDOW + 0.004))
                    for t in np.linspace(0, 2 * math.pi, 48, endpoint=False)]
            cv = wall.verts.new(ctr)
            for i in range(48):
                f = wall.faces.new((cv, ring[i], ring[(i + 1) % 48]))
                if f.normal.dot(axis) < 0:
                    f.normal_flip()
                for lp in f.loops:
                    lp[uvl].uv = (uv_dark[0] + 0.001, uv_dark[1] + 0.001)
        made.append((name, len(dead), wall))
    return made


def add_object(name, bm, bone, mat_list, world=Matrix.Identity(4), coll=None):
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for m in mat_list:
        me.materials.append(m)
    ob = bpy.data.objects.new(name, me)
    (coll or bpy.data.objects['Pelvis_Centre'].users_collection[0]).objects.link(ob)
    arm = pc.rig()
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = bone
    bpy.context.view_layer.update()
    ob.matrix_world = world
    return ob


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    src, mats = import_motor()
    for m in mats:
        m.name = 'Hip_Motor'
        break
    c, axis, e1, rmax, front = frame_of(src)
    scale = R_STATOR / rmax
    dec = decimate(src, TRIS)
    rot_bm, sta_bm = split(dec, c, axis, front, scale)
    print('MOTOR src tris', sum(len(p.vertices) - 2 for p in src.polygons), 'decimated',
          sum(len(p.vertices) - 2 for p in dec.polygons), 'scale', round(scale, 5), 'rmax', round(rmax, 4))
    fill = bpy.data.materials['Pelvis_Fill']
    # a dark strip of the fill atlas: centre UV of the left cuff's wall
    cf = bpy.data.objects['Left_01_Hip_Fill'].data
    uvs = np.empty(len(cf.loops) * 2)
    cf.uv_layers.active.data.foreach_get('uv', uvs)
    uv_dark = tuple(np.median(uvs.reshape(-1, 2), axis=0))
    leg_coll = {'Left': bpy.data.objects['Left_01_Hip'].users_collection[0],
                'Right': bpy.data.objects['Right_01_Hip'].users_collection[0]}
    for s, side, mirror in (('L', 'Left', 1.0), ('R', 'Right', -1.0)):
        b = arm.data.bones[f'Hip_Flex.{s}']
        pivot = arm.matrix_world @ b.head_local
        x_axis = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).col[0].normalized()
        outward = x_axis if x_axis.x * mirror > 0 else -x_axis
        d = surface_x(side, pivot, outward)
        face_c = pivot + outward * (d - RECESS)
        # motor local frame: +X = outward axis; build world matrix (mirror for the right side)
        up = Vector((0, 0, 1))
        y = up.cross(outward).normalized()
        z = outward.cross(y).normalized()
        R = Matrix((outward, y, z)).transposed().to_4x4()
        world = Matrix.Translation(face_c) @ R
        cup = min(WALL, d - SOCKET_CLEAR)
        keep_front = 0.006
        for kind, bmsrc, bone in (('Stator', sta_bm, 'Pelvis'), ('Rotor', rot_bm, f'Hip_Flex.{s}')):
            bm2 = bmsrc.copy()
            # the drum must fit in the cup: squash everything behind the front 6 mm along the axis
            xmin = min(v.co.x for v in bm2.verts)
            room = cup - RECESS - 0.002
            if -xmin > room:
                f = (room - keep_front) / (-xmin - keep_front)
                for v in bm2.verts:
                    if v.co.x < -keep_front:
                        v.co.x = -keep_front + (v.co.x + keep_front) * f
                print('MOTOR', side, kind, 'depth', round(-xmin, 4), '-> squashed to', round(room, 4))
            if mirror < 0:  # keep the same handedness of detail: mirror the local Y (front/back) so ports point back
                bmesh.ops.scale(bm2, vec=(1, -1, 1), verts=bm2.verts)
                bmesh.ops.reverse_faces(bm2, faces=bm2.faces)
            bm2.transform(world)
            ob = add_object(f'{side}_Hip_Motor_{kind}', bm2, bone, list(dec.materials), coll=leg_coll[side])
            print('MOTOR', ob.name, len(ob.data.polygons), 'faces', 'bone', bone)
        made = cut_window(side, pivot, outward, uv_dark, cup)
        for name, nd, wall in made:
            ob = add_object(f'{name}_Window_Fill', wall, f'Hip_Rot.{s}', [fill], coll=leg_coll[side])
            print('WINDOW', name, 'removed faces', nd, 'wall faces', len(ob.data.polygons))
        print('MOTOR', side, 'pivot', tuple(round(x, 4) for x in pivot), 'surface along axis', round(d, 4),
              'front face', tuple(round(x, 4) for x in face_c))
    rot_bm.free()
    sta_bm.free()
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('MOTOR SAVED', OUT)


main()
