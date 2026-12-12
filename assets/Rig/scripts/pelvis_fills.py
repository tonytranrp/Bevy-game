"""v7 pelvis build, step 2: fill geometry behind every cut (headless Blender 5.3):

    blender -b IN.blend --python pelvis_fills.py -- OUT.blend

Creates, all with material Pelvis_Fill (textured by Meshy later; UV atlas shared, see pelvis_fill_uv.py):
- <piece>_Fill: the inside of each cut plate edge = a wall from the open edge 10 mm straight inward (along the
  surface normal) and a 6 mm lip at that depth reaching under the neighbour (so a gap never shows the hollow
  body). Built for every border of a moving piece, for the fixed pieces' borders that touch a moving piece, and for
  the open rims (leg openings, cuff tops). Same bone as its piece (rigid). Original vertices are not touched.
- <Side>_Hip_Liner: the hollow behind the moving plates: the plates of that side plus a 15 mm band of the fixed
  neighbours, offset 14 mm inward, decimated to <= 6k triangles, on bone Pelvis.
"""

import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

OUT = sys.argv[sys.argv.index('--') + 1]
WALL = 0.010
LIP = 0.006
LINER_DEPTH = 0.014
LINER_BAND = 0.015
LINER_TRIS = 6000
MOVING = ['Left_Hip_Plate_Side', 'Left_Hip_Plate_Back', 'Right_Hip_Plate_Side', 'Right_Hip_Plate_Back']
FIXED = ['Pelvis_Belt', 'Pelvis_Centre']
CUFFS = ['Left_01_Hip', 'Right_01_Hip']
STATIC_NEIGHBOURS = ['Body_Torso', 'Belt_Pouch_Left', 'Belt_Pouch_Right']


def fill_material():
    m = bpy.data.materials.get('Pelvis_Fill')
    if m is None:
        m = bpy.data.materials.new('Pelvis_Fill')
        m.use_nodes = True
        b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
        b.inputs['Base Color'].default_value = (0.03, 0.03, 0.033, 1)
        b.inputs['Roughness'].default_value = 0.5
    return m


def welded_world_bm(obj):
    """bmesh of the object in WORLD space, coincident vertices welded (topology for walls / offsets)."""
    bm = bmesh.new()
    if any(m.type == 'ARMATURE' for m in obj.modifiers):
        bm.from_mesh(obj.data)  # rest pose: the armature modifier is identity at rest
    else:
        bm.from_mesh(obj.data)
    bm.transform(obj.matrix_world)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-7)
    bm.normal_update()
    return bm


def key(co):
    return (round(co.x * 1e6), round(co.y * 1e6), round(co.z * 1e6))


def boundary_index(names):
    """position key -> set of object names that have an open (boundary) vertex there."""
    idx = {}
    for n in names:
        ob = bpy.data.objects.get(n)
        if ob is None:
            continue
        bm = welded_world_bm(ob)
        for e in bm.edges:
            if e.is_boundary:
                for v in e.verts:
                    idx.setdefault(key(v.co), set()).add(n)
        bm.free()
    return idx


def build_walls(obj, bidx, wanted):
    """Wall + lip geometry for the boundary edges of obj accepted by wanted(neighbours: set)."""
    bm = welded_world_bm(obj)
    out = bmesh.new()
    vmap = {}

    def inner(v):
        if v.index not in vmap:
            n = v.normal if v.normal.length > 0.5 else Vector((0, 0, 1))
            vmap[v.index] = (v.co - n * WALL)
        return vmap[v.index]

    count = 0
    for e in bm.edges:
        if not e.is_boundary:
            continue
        a, b = e.verts
        na = bidx.get(key(a.co), set()) - {obj.name}
        nb = bidx.get(key(b.co), set()) - {obj.name}
        if not wanted(na & nb):
            continue
        f = e.link_faces[0]
        # orient: in f's loop order find a -> b
        for lp in f.loops:
            if lp.vert == a and lp.link_loop_next.vert == b:
                break
            if lp.vert == b and lp.link_loop_next.vert == a:
                a, b = b, a
                break
        ai, bi = inner(a), inner(b)
        # tangent toward the gap (away from f), at the edge
        edge_dir = (b.co - a.co).normalized()
        nf = f.normal
        t_out = edge_dir.cross(nf).normalized()  # right of a->b on the outside = away from f's interior
        a2, b2 = ai + t_out * LIP, bi + t_out * LIP
        vs = [out.verts.new(p) for p in (b.co, a.co, ai, bi)]
        out.faces.new(vs)
        ls = [out.verts.new(p) for p in (bi, ai, a2, b2)]
        try:
            out.faces.new(ls)
        except ValueError:
            pass
        count += 1
    bm.free()
    bmesh.ops.remove_doubles(out, verts=out.verts, dist=1e-6)
    return out, count


def make_object(name, bm, parent_obj, mat):
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    parent_obj.users_collection[0].objects.link(ob)
    me.materials.append(mat)
    arm = pc.rig()
    # world-space mesh -> parent to the same bone with identity world matrix
    if parent_obj.parent_type == 'BONE':
        bone = parent_obj.parent_bone
    else:
        bone = next(g.name for g in parent_obj.vertex_groups)  # rigid skinned leg part: its one bone
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = bone
    bpy.context.view_layer.update()
    from mathutils import Matrix
    ob.matrix_world = Matrix.Identity(4)
    return ob


def build_liner(side_name, objs, band_objs, mat):
    bm = bmesh.new()
    for o in objs:
        b2 = welded_world_bm(o)
        me = bpy.data.meshes.new('_tmp')
        b2.to_mesh(me)
        b2.free()
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
    # moving border points
    kd_pts = []
    for o in objs:
        b2 = welded_world_bm(o)
        kd_pts += [v.co.copy() for e in b2.edges if e.is_boundary for v in e.verts]
        b2.free()
    kd = KDTree(len(kd_pts))
    for i, p in enumerate(kd_pts):
        kd.insert(p, i)
    kd.balance()
    for o in band_objs:
        b2 = welded_world_bm(o)
        dead = [f for f in b2.faces if kd.find(f.calc_center_median())[2] > LINER_BAND]
        bmesh.ops.delete(b2, geom=dead, context='FACES')
        me = bpy.data.meshes.new('_tmp')
        b2.to_mesh(me)
        b2.free()
        bm.from_mesh(me)
        bpy.data.meshes.remove(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bm.normal_update()
    for v in bm.verts:
        v.co = v.co - v.normal * LINER_DEPTH
    me = bpy.data.meshes.new('_liner')
    bm.to_mesh(me)
    bm.free()
    tmp = bpy.data.objects.new('_liner_tmp', me)
    bpy.context.scene.collection.objects.link(tmp)
    ntri = sum(len(p.vertices) - 2 for p in me.polygons)
    mod = tmp.modifiers.new('dec', 'DECIMATE')
    mod.ratio = min(1.0, LINER_TRIS / max(ntri, 1))
    dg = bpy.context.evaluated_depsgraph_get()
    ev = tmp.evaluated_get(dg)
    bmo = bmesh.new()
    bmo.from_mesh(ev.to_mesh())
    ev.to_mesh_clear()
    bpy.data.objects.remove(tmp)
    bpy.data.meshes.remove(me)
    bmesh.ops.triangulate(bmo, faces=bmo.faces)
    return bmo


def main():
    pc.clear_pose()
    bpy.context.view_layer.update()
    mat = fill_material()
    allp = MOVING + FIXED + CUFFS + STATIC_NEIGHBOURS
    bidx = boundary_index(allp)
    report = {}
    for n in MOVING:
        bm, c = build_walls(bpy.data.objects[n], bidx, lambda nb: not (nb & set(STATIC_NEIGHBOURS)))
        ob = make_object(n + '_Fill', bm, bpy.data.objects[n], mat)
        report[ob.name] = (c, len(ob.data.polygons))
    mv = set(MOVING)
    for n in FIXED:
        # the belt only where it meets a moving plate (its pouch-stump rims abut the pouches); the centre also
        # on its open crotch rims at the leg openings
        rule = (lambda nb: bool(nb & mv)) if n == 'Pelvis_Belt' else (lambda nb: bool(nb & mv) or not nb)
        bm, c = build_walls(bpy.data.objects[n], bidx, rule)
        ob = make_object(n + '_Fill', bm, bpy.data.objects[n], mat)
        report[ob.name] = (c, len(ob.data.polygons))
    for n in CUFFS:
        bm, c = build_walls(bpy.data.objects[n], bidx, lambda nb: True)  # the cuff top rim meets the moving plates
        ob = make_object(n + '_Fill', bm, bpy.data.objects[n], mat)
        report[ob.name] = (c, len(ob.data.polygons))
    for side in ('Left', 'Right'):
        objs = [bpy.data.objects[f'{side}_Hip_Plate_Side'], bpy.data.objects[f'{side}_Hip_Plate_Back']]
        bm = build_liner(side, objs, [bpy.data.objects['Pelvis_Belt'], bpy.data.objects['Pelvis_Centre']], mat)
        ob = make_object(f'{side}_Hip_Liner', bm, bpy.data.objects['Pelvis_Centre'], mat)
        report[ob.name] = ('liner', len(ob.data.polygons))
    for k, v in report.items():
        print('FILLS', k, v)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('FILLS SAVED', OUT)


if __name__ == '__main__':
    main()
