"""v7.1 pelvis rework on top of the v7 blend (headless Blender 5.3):

    blender -b IN.blend --python pelvis_v71.py -- OUT.blend

Round-2 changes (COORD review of v7: floating butt plates, toothed motor windows, crossings, holes at deep flex):
1. Hip_Plate_Back.<s> hinges at the butt plate's TOP edge (centroid of its top 12 mm of border vertices), not at the
   hip ball: the plate stays on the glute and its lower edge follows the thigh. Children keep their world place.
2. Cuff tuck: 01_Hip vertices within 25 mm of the cuff's top rim (on the hip cut plane C0) move up to 3.5 mm inward
   (smoothstep fade): the thigh top slides UNDER the torso band like a real overlap.
3. Walls rebuilt without lips, 10 mm deep, their inner edge set back 1.5 mm into their own piece (neighbouring
   walls part in a V instead of lying on each other).
4. Liners removed; the moving plates get an inner SKIN instead (the plate offset 10 mm inward = the wall bottoms,
   reversed, decimated with the border kept): each plate is a closed shell, so a gap or a look up under a plate
   never shows a back face.
5. Caps (the old flat C0 caps, rebuilt as fills): the cuff top 12 mm down into the thigh (Hip_Rot) and the torso
   leg opening 12 mm up into the torso (Pelvis), each with the part inside the hip ball / socket spheres removed
   (spheres about the pivot: they never cross the caps whatever the hip pose).
6. Motor bezels: a 4.5 mm wide ring over the window edge, its profile following the cuff surface (ray cast), its
   inner lip dipping 3 mm into the window: hides the whole-face teeth of the cut. Bone Hip_Rot.<s>.
All new fills use material Pelvis_Fill (new UV atlas + Meshy retexture afterwards: pelvis_fill_uv.py).
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402
import pelvis_fills as pf  # noqa: E402

OUT = sys.argv[sys.argv.index('--') + 1]
SIDES = (('L', 'Left'), ('R', 'Right'))
C0 = {'L': (Vector((0.06, 0.0, -0.015)), Vector((0.481919, 0.0, -0.876216)).normalized()),
      'R': (Vector((-0.06, 0.0, -0.015)), Vector((-0.481919, 0.0, -0.876216)).normalized())}
WALL, SETBACK = 0.010, 0.0015
RIM_WALL = 0.0005   # plate walls on the leg-opening rim: the tucked cuff (3.5 mm) slides under them
CUFF_RIM_WALL = 0.002
SKIN_THIN, SKIN_THIN_D, SKIN_FULL_D = 0.0005, 0.030, 0.050  # plate skin depth near the cuff rim
CENTRE_WALL = 0.005
BELT_WALL = 0.003
MOTOR_RADIAL = 0.86   # drum r 35 -> 30.1 mm: 6.4 mm clearance to the window edge for abduction / rotation
TUCK, TUCK_BAND = 0.0035, 0.025
PLATE_TUCK, PLATE_BAND = 0.0025, 0.020   # moving plates slide UNDER the fixed belt / centre (back also under the side band)
CAP_RECESS = 0.002
CAP_INSET = 0.0035
SKIN_TRIS = {'Side': 5000, 'Back': 2500}
SKIN_RIM_GAP = 0.030
R_WINDOW = 0.0365
MOVING = ['Left_Hip_Plate_Side', 'Left_Hip_Plate_Back', 'Right_Hip_Plate_Side', 'Right_Hip_Plate_Back']
REPORT = {}


def double_side(bm, gap=0.0005):
    """Adds a reversed copy `gap` behind every face (along the face normals): a sheet seen from either side."""
    bm.normal_update()
    geom = bmesh.ops.duplicate(bm, geom=bm.faces[:])['geom']
    faces = [g for g in geom if isinstance(g, bmesh.types.BMFace)]
    verts = [g for g in geom if isinstance(g, bmesh.types.BMVert)]
    for v in verts:
        v.co = v.co - v.normal * gap
    bmesh.ops.reverse_faces(bm, faces=faces)


def smoothstep(x):
    x = min(1.0, max(0.0, x))
    return x * x * (3 - 2 * x)


def hinge_back_bones(arm):
    hinges = {}
    for s, side in SIDES:
        plate = bpy.data.objects[f'{side}_Hip_Plate_Back']
        bm = pf.welded_world_bm(plate)
        bverts = [v.co.copy() for e in bm.edges if e.is_boundary for v in e.verts]
        bm.free()
        zmax = max(p.z for p in bverts)
        top = [p for p in bverts if p.z > zmax - 0.012]
        hinges[s] = sum(top, Vector()) / len(top)
    kids = {o: o.matrix_world.copy() for o in bpy.data.objects
            if o.parent == arm and o.parent_type == 'BONE' and o.parent_bone.startswith('Hip_Plate_Back')}
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode='EDIT')
    for s, _ in SIDES:
        eb = arm.data.edit_bones[f'Hip_Plate_Back.{s}']
        d = eb.tail - eb.head
        roll = eb.roll
        eb.head = arm.matrix_world.inverted() @ hinges[s]
        eb.tail = eb.head + d
        eb.roll = roll
    bpy.ops.object.mode_set(mode='OBJECT')
    bpy.context.view_layer.update()
    for o, mw in kids.items():
        o.matrix_world = mw
    for s, _ in SIDES:
        arm.data.bones[f'Hip_Plate_Back.{s}']['pivot'] = 'butt plate top edge (hinge), not the hip ball'
    REPORT['hinges'] = {s: tuple(round(x, 4) for x in h) for s, h in hinges.items()}


def tuck_cuffs():
    for s, side in SIDES:
        ob = bpy.data.objects[f'{side}_01_Hip']
        p0, n0 = C0[s]
        bm = pf.welded_world_bm(ob)
        rim = [v.co.copy() for e in bm.edges if e.is_boundary for v in e.verts if abs((v.co - p0).dot(n0)) < 3e-5]
        nrm = {pf.key(v.co): v.normal.copy() for v in bm.verts}
        bm.free()
        kd = KDTree(len(rim))
        for i, p in enumerate(rim):
            kd.insert(p, i)
        kd.balance()
        mw = ob.matrix_world
        inv = mw.inverted()
        moved, worst = 0, 0.0
        for v in ob.data.vertices:
            w = mw @ v.co
            d = kd.find(w)[2]
            if d >= TUCK_BAND:
                continue
            n = nrm.get(pf.key(w))
            if n is None or n.length < 0.5:
                continue
            off = TUCK * smoothstep(1.0 - d / TUCK_BAND)
            v.co = inv @ (w - n * off)
            moved += 1
            worst = max(worst, off)
        ob.data.update()
        REPORT[f'tuck {side}'] = (moved, round(worst * 1000, 2), len(rim))


def tuck_field(piece, border_pts, amount, band, extra=()):
    """Moves piece vertices near border_pts inward (piece normal) by amount x smoothstep(1 - d / band); fills of the
    piece (extra) move with their nearest piece vertex. Returns (moved vertices, max mm)."""
    if not border_pts:
        return 0, 0.0
    kd = KDTree(len(border_pts))
    for i, p in enumerate(border_pts):
        kd.insert(p, i)
    kd.balance()
    bm = pf.welded_world_bm(piece)
    disp = {}
    pts = []
    for v in bm.verts:
        d = kd.find(v.co)[2]
        off = amount * smoothstep(1.0 - d / band) if d < band else 0.0
        n = v.normal if v.normal.length > 0.5 else Vector((0, 0, 1))
        disp[pf.key(v.co)] = -n * off
        pts.append((v.co.copy(), -n * off))
    bm.free()
    kd2 = KDTree(len(pts))
    for i, (p, _) in enumerate(pts):
        kd2.insert(p, i)
    kd2.balance()
    moved, worst = 0, 0.0
    for ob in (piece, *extra):
        mw = ob.matrix_world
        inv = mw.inverted()
        for v in ob.data.vertices:
            w = mw @ v.co
            dv = disp.get(pf.key(w)) if ob is piece else None
            if dv is None:
                dv = pts[kd2.find(w)[1]][1]
            if dv.length > 0:
                v.co = inv @ (w + dv)
                if ob is piece:
                    moved += 1
                    worst = max(worst, dv.length)
        ob.data.update()
    return moved, round(worst * 1000, 2)


def shrink_motor(arm, s, side):
    b = arm.data.bones[f'Hip_Flex.{s}']
    pivot = arm.matrix_world @ b.head_local
    ax = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).col[0].normalized()
    for kind in ('Stator', 'Rotor'):
        ob = bpy.data.objects[f'{side}_Hip_Motor_{kind}']
        mw = ob.matrix_world
        inv = mw.inverted()
        for v in ob.data.vertices:
            w = mw @ v.co
            rel = w - pivot
            a = rel.dot(ax)
            v.co = inv @ (pivot + ax * a + (rel - ax * a) * MOTOR_RADIAL)
        ob.data.update()


def remove(names):
    for n in names:
        o = bpy.data.objects.get(n)
        if o:
            bpy.data.objects.remove(o)


def walls(obj, bidx, wanted, mat, depth=WALL, double=True):
    """Walls 10 mm straight in, inner edge set back into the own piece; returns (object, inner edge map)."""
    bm = pf.welded_world_bm(obj)
    out = bmesh.new()
    inner = {}
    count = 0
    quads = []
    acc = {}
    for e in bm.edges:
        if not e.is_boundary:
            continue
        a, b = e.verts
        na = bidx.get(pf.key(a.co), set()) - {obj.name}
        nb = bidx.get(pf.key(b.co), set()) - {obj.name}
        if not wanted(na & nb):
            continue
        f = e.link_faces[0]
        for lp in f.loops:
            if lp.vert == b and lp.link_loop_next.vert == a:
                a, b = b, a
                break
        t_out = (b.co - a.co).normalized().cross(f.normal).normalized()
        nbr = na & nb
        cuffs = {'Left_01_Hip', 'Right_01_Hip', 'Left_02_Thigh', 'Right_02_Thigh'}
        dep = CUFF_RIM_WALL if obj.name in cuffs else RIM_WALL if (not nbr or nbr & cuffs) else depth
        for v in (a, b):
            n = v.normal if v.normal.length > 0.5 else f.normal
            p = v.co - n * dep - t_out * SETBACK * dep / WALL
            s0, c0 = acc.get(v.index, (Vector(), 0))
            acc[v.index] = (s0 + p, c0 + 1)
        quads.append((a, b))
        count += 1
    inner = {i: sp / c for i, (sp, c) in acc.items()}
    for a, b in quads:
        out.faces.new([out.verts.new(p) for p in (b.co, a.co, inner[a.index], inner[b.index])])
    keys = {pf.key(v.co): inner[v.index] for v in bm.verts if v.index in inner}
    bm.free()
    bmesh.ops.remove_doubles(out, verts=out.verts, dist=1e-6)
    if double:
        double_side(out, 0.0003)  # a wall is seen from the gap and, past a lifted edge, from behind
    ob = pf.make_object(obj.name + '_Fill', out, obj, mat)
    REPORT[ob.name] = (count, len(ob.data.polygons))
    return ob, keys


def skin(obj, inner_keys, target, mat, keep_away=None):
    """The plate offset 10 mm inward (border = the wall bottoms), reversed, decimated with the border kept."""
    bm = pf.welded_world_bm(obj)
    for v in bm.verts:
        k = pf.key(v.co)
        if k in inner_keys:
            v.co = inner_keys[k]
        else:
            depth = WALL
            if keep_away is not None:
                d = keep_away.find(v.co)[2]
                t = smoothstep((d - SKIN_THIN_D) / (SKIN_FULL_D - SKIN_THIN_D))
                depth = SKIN_THIN + (WALL - SKIN_THIN) * t
            v.co = v.co - v.normal * depth
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
    me = bpy.data.meshes.new('_skin')
    bm.to_mesh(me)
    border = {v.index for e in bm.edges if e.is_boundary for v in e.verts}
    bm.free()
    tmp = bpy.data.objects.new('_skin_tmp', me)
    bpy.context.scene.collection.objects.link(tmp)
    g = tmp.vertex_groups.new(name='interior')
    g.add([i for i in range(len(me.vertices)) if i not in border], 1.0, 'REPLACE')
    ntri = sum(len(p.vertices) - 2 for p in me.polygons)
    mod = tmp.modifiers.new('dec', 'DECIMATE')
    mod.ratio = min(1.0, target / max(ntri, 1))
    mod.vertex_group = 'interior'
    dg = bpy.context.evaluated_depsgraph_get()
    ev = tmp.evaluated_get(dg)
    out = bmesh.new()
    out.from_mesh(ev.to_mesh())
    ev.to_mesh_clear()
    bpy.data.objects.remove(tmp)
    bpy.data.meshes.remove(me)
    bmesh.ops.triangulate(out, faces=out.faces)
    double_side(out)
    ob = pf.make_object(obj.name + '_Skin', out, obj, mat)
    REPORT[ob.name] = len(ob.data.polygons)


def seam_skin(obj, seam_pts, depth, reach, mat):
    """A fixed piece's faces within `reach` of a moving seam, offset `depth` inward and reversed: a gap opening at that
    seam shows this inner face instead of the hollow torso."""
    if not seam_pts:
        return
    kd = KDTree(len(seam_pts))
    for i, p in enumerate(seam_pts):
        kd.insert(p, i)
    kd.balance()
    bm = pf.welded_world_bm(obj)
    dead = [f for f in bm.faces if kd.find(f.calc_center_median())[2] > reach]
    bmesh.ops.delete(bm, geom=dead, context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.normal_update()
    for v in bm.verts:
        v.co = v.co - v.normal * depth
    double_side(bm)  # seen from outside through the gap and from below through the band / belt opening
    ob = pf.make_object(obj.name + '_Seam_Skin', bm, obj, mat)
    REPORT[ob.name] = len(ob.data.polygons)


def inner_shell(obj, depth, target, mat):
    """The fixed piece offset `depth` inward, reversed and decimated: its inside, seen through any opened seam, is a
    textured fill instead of a back face."""
    bm = pf.welded_world_bm(obj)
    for v in bm.verts:
        v.co = v.co - v.normal * depth
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
    me = bpy.data.meshes.new('_shell')
    bm.to_mesh(me)
    bm.free()
    tmp = bpy.data.objects.new('_shell_tmp', me)
    bpy.context.scene.collection.objects.link(tmp)
    ntri = sum(len(p.vertices) - 2 for p in me.polygons)
    mod = tmp.modifiers.new('dec', 'DECIMATE')
    mod.ratio = min(1.0, target / max(ntri, 1))
    dg = bpy.context.evaluated_depsgraph_get()
    ev = tmp.evaluated_get(dg)
    out = bmesh.new()
    out.from_mesh(ev.to_mesh())
    ev.to_mesh_clear()
    bpy.data.objects.remove(tmp)
    bpy.data.meshes.remove(me)
    bmesh.ops.triangulate(out, faces=out.faces)
    ob = pf.make_object(obj.name + '_Inner_Skin', out, obj, mat)
    REPORT[ob.name] = len(ob.data.polygons)


def rim_loop(ob, s):
    """Ordered rim points of the cuff top (boundary on C0), world space."""
    p0, n0 = C0[s]
    bm = pf.welded_world_bm(ob)
    edges = [e for e in bm.edges if e.is_boundary and all(abs((v.co - p0).dot(n0)) < 3e-5 for v in e.verts)]
    adj = {}
    for e in edges:
        a, b = e.verts
        adj.setdefault(a.index, []).append(b.index)
        adj.setdefault(b.index, []).append(a.index)
    co = {v.index: v.co.copy() for v in bm.verts}
    bm.free()
    start = next(iter(adj))
    loop, prev, cur = [start], None, start
    while True:
        nxt = [x for x in adj[cur] if x != prev]
        if not nxt or nxt[0] == start:
            break
        prev, cur = cur, nxt[0]
        loop.append(cur)
        if len(loop) > len(adj) + 2:
            break
    return [co[i] for i in loop]


def wall_inner_loop(fill_ob, piece):
    """Ordered inner (bottom) loop of a wall object = its border vertices that are not on the piece."""
    pk = set()
    bmp = pf.welded_world_bm(piece)
    pk = {pf.key(v.co) for v in bmp.verts}
    bmp.free()
    bm = pf.welded_world_bm(fill_ob)
    edges = [e for e in bm.edges if e.is_boundary and not any(pf.key(v.co) in pk for v in e.verts)]
    adj = {}
    for e in edges:
        a, b = e.verts
        adj.setdefault(a.index, []).append(b.index)
        adj.setdefault(b.index, []).append(a.index)
    co = {v.index: v.co.copy() for v in bm.verts}
    bm.free()
    best = []
    seen = set()
    for start in adj:
        if start in seen:
            continue
        loop, prev, cur = [start], None, start
        seen.add(start)
        while True:
            nxt = [x for x in adj[cur] if x != prev and (x not in seen or x == start)]
            if not nxt or nxt[0] == start:
                break
            prev, cur = cur, nxt[0]
            seen.add(cur)
            loop.append(cur)
        if len(loop) > len(best):
            best = loop
    return [co[i] for i in best]


def cap(points, shift, pivot, r_excl, flip):
    bm = bmesh.new()
    c = sum(points, Vector()) / len(points)
    vs = [bm.verts.new(p + shift + (c - p).normalized() * CAP_INSET) for p in points]
    for i in range(len(vs)):
        bm.edges.new((vs[i], vs[(i + 1) % len(vs)]))
    bmesh.ops.triangle_fill(bm, use_beauty=True, use_dissolve=False, edges=bm.edges[:])
    for _ in range(6):
        long = [e for e in bm.edges if e.calc_length() > 0.004]
        if not long:
            break
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=False)
        bmesh.ops.triangulate(bm, faces=bm.faces)
    dead = [f for f in bm.faces if any((v.co - pivot).length < r_excl for v in f.verts)]
    bmesh.ops.delete(bm, geom=dead, context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    # planar: merge back into few faces (the subdivision only served the clean inner cut-out)
    bmesh.ops.dissolve_limit(bm, angle_limit=0.02, verts=bm.verts[:], edges=bm.edges[:])
    bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method='BEAUTY', ngon_method='BEAUTY')
    bm.normal_update()
    want = flip
    for f in bm.faces:
        if f.normal.dot(want) < 0:
            f.normal_flip()
    return bm


def bezel(side, s, arm, mat):
    b = arm.data.bones[f'Hip_Flex.{s}']
    pivot = arm.matrix_world @ b.head_local
    ax = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3()).col[0].normalized()
    if (ax.x > 0) != (s == 'L'):
        ax = -ax
    tris, verts = [], []
    for name in (f'{side}_01_Hip', f'{side}_02_Thigh'):
        ob = bpy.data.objects[name]
        base = len(verts)
        verts += [ob.matrix_world @ v.co for v in ob.data.vertices]
        tris += [[base + i for i in p.vertices] for p in ob.data.polygons]
    bvh = BVHTree.FromPolygons(verts, tris)
    u = ax.cross(Vector((0, 0, 1))).normalized()
    v = ax.cross(u).normalized()
    radii = (0.0335, 0.0365, 0.0395, 0.0410)
    lift = (-0.0008, 0.0015, 0.0017, 0.0002)
    n_ang = 96
    bm = bmesh.new()
    rings = []
    for i in range(n_ang):
        t = 2 * math.pi * i / n_ang
        dirr = u * math.cos(t) + v * math.sin(t)
        hit, _, _, _ = bvh.ray_cast(pivot + ax * 0.5 + dirr * 0.0425, -ax, 1.0)
        h = (hit - pivot).dot(ax) if hit is not None else 0.085
        rings.append([bm.verts.new(pivot + dirr * r + ax * (h + l)) for r, l in zip(radii, lift)])
    for i in range(n_ang):
        a, c = rings[i], rings[(i + 1) % n_ang]
        for j in range(len(radii) - 1):
            f = bm.faces.new((a[j], c[j], c[j + 1], a[j + 1]))
            f.normal_update()
            if f.normal.dot(ax) < 0:
                f.normal_flip()
    bmesh.ops.triangulate(bm, faces=bm.faces)
    # closed ring: underside 1 mm below the top + inner and outer side walls (no back face is ever seen)
    under = [[bm.verts.new(v.co - ax * 0.001) for v in ring] for ring in rings]
    m = len(radii)
    for i in range(n_ang):
        a, c = under[i], under[(i + 1) % n_ang]
        for j in range(m - 1):
            f = bm.faces.new((a[j], a[j + 1], c[j + 1], c[j]))
            f.normal_update()
            if f.normal.dot(ax) > 0:
                f.normal_flip()
        for j, sgn in ((0, -1.0), (m - 1, 1.0)):
            t0, t1 = rings[i][j], rings[(i + 1) % n_ang][j]
            f = bm.faces.new((t0, t1, c[j], a[j]))
            f.normal_update()
            mid = (t0.co + t1.co) / 2 - pivot
            radial = (mid - ax * mid.dot(ax)).normalized() * sgn
            if f.normal.dot(radial) < 0:
                f.normal_flip()
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    ob = pf.make_object(f'{side}_Hip_Motor_Bezel', bm, bpy.data.objects[f'{side}_01_Hip'], mat)
    REPORT[ob.name] = len(ob.data.polygons)


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    mat = pf.fill_material()
    hinge_back_bones(arm)
    loops = {s: rim_loop(bpy.data.objects[f'{side}_01_Hip'], s) for s, side in SIDES}
    remove([o.name for o in bpy.data.objects if o.name.endswith(('_Hip_Liner',)) or
            (o.name.endswith('_Fill') and 'Window' not in o.name)])
    bidx = pf.boundary_index(pf.MOVING + pf.FIXED + pf.CUFFS + pf.STATIC_NEIGHBOURS)
    mv = set(MOVING)
    inner = {}
    for n in MOVING:
        _, inner[n] = walls(bpy.data.objects[n], bidx, lambda nb: not (nb & set(pf.STATIC_NEIGHBOURS)), mat)
    walls(bpy.data.objects['Pelvis_Belt'], bidx, lambda nb: bool(nb & mv), mat, BELT_WALL)
    for fixed in ('Pelvis_Belt', 'Pelvis_Centre'):
        ob = bpy.data.objects[fixed]
        bm = pf.welded_world_bm(ob)
        pts = [v.co.copy() for e in bm.edges if e.is_boundary for v in e.verts if bidx.get(pf.key(v.co), set()) & mv]
        bm.free()
        # (seam skins 8 mm under the belt / centre were tried; with the inner shells they only added crossings)
        inner_shell(ob, 0.0015, 6000 if fixed == 'Pelvis_Belt' else 3000, mat)
    walls(bpy.data.objects['Pelvis_Centre'], bidx, lambda nb: bool(nb & mv) or not nb, mat, CENTRE_WALL)
    for n in pf.CUFFS:
        walls(bpy.data.objects[n], bidx, lambda nb: True, mat, double=False)  # closed by the cuff cap
    for side in ('Left', 'Right'):
        for part in ('01_Hip', '02_Thigh'):
            wob = bpy.data.objects.get(f'{side}_{part}_Window_Fill')
            if wob is not None and 'double_sided' not in wob:
                bm = bmesh.new()
                bm.from_mesh(wob.data)
                double_side(bm, 0.0003)
                bm.to_mesh(wob.data)
                bm.free()
                wob['double_sided'] = True
    rim_kd = {}
    for s, side in SIDES:
        kd = KDTree(len(loops[s]))
        for i, p in enumerate(loops[s]):
            kd.insert(p, i)
        kd.balance()
        rim_kd[side] = kd
    for n in MOVING:
        skin(bpy.data.objects[n], inner[n], SKIN_TRIS['Side' if 'Side' in n else 'Back'], mat, rim_kd[n.split('_')[0]])
    for s, side in SIDES:
        p0, n0 = C0[s]
        pivot = arm.matrix_world @ arm.data.bones[f'Hip_Flex.{s}'].head_local
        loop = loops[s]
        # (a fixed torso leg cap was tried: the moving side band crossed it, 3,050 px over 21 poses -> dropped)
        bezel(side, s, arm, mat)
        if 'motor_shrunk' not in arm.data.bones[f'Hip_Flex.{s}']:
            shrink_motor(arm, s, side)
            arm.data.bones[f'Hip_Flex.{s}']['motor_shrunk'] = MOTOR_RADIAL
    # tucks last, on the untucked neighbour index: every moving seam becomes an overlap
    for s, side in SIDES:
        cuff = bpy.data.objects[f'{side}_01_Hip']
        REPORT[f'tuck {cuff.name}'] = tuck_field(cuff, loops[s], TUCK, TUCK_BAND, (bpy.data.objects[f'{side}_01_Hip_Fill'],))
        for kind, under in (('Side', {'Pelvis_Belt', 'Pelvis_Centre'}),
                            ('Back', {'Pelvis_Belt', 'Pelvis_Centre', f'{side}_Hip_Plate_Side'})):
            piece = bpy.data.objects[f'{side}_Hip_Plate_{kind}']
            bm = pf.welded_world_bm(piece)
            pts = [v.co.copy() for e in bm.edges if e.is_boundary for v in e.verts
                   if bidx.get(pf.key(v.co), set()) & under]
            bm.free()
            extra = (bpy.data.objects[piece.name + '_Fill'], bpy.data.objects[piece.name + '_Skin'])
            REPORT[f'tuck {piece.name}'] = tuck_field(piece, pts, PLATE_TUCK, PLATE_BAND, extra)
    # cuff caps last: closed exactly on the (tucked) bottom loop of the cuff's rim walls
    global CAP_INSET
    CAP_INSET = 0.0
    for s, side in SIDES:
        p0, n0 = C0[s]
        pivot = arm.matrix_world @ arm.data.bones[f'Hip_Flex.{s}'].head_local
        cuff = bpy.data.objects[f'{side}_01_Hip']
        loop = wall_inner_loop(bpy.data.objects[f'{side}_01_Hip_Fill'], cuff)
        ob = pf.make_object(f'{side}_01_Hip_Cap', cap(loop, Vector(), pivot, 0.067, -n0), cuff, mat)
        REPORT[ob.name] = (len(ob.data.polygons), len(loop))
    for k, v in REPORT.items():
        print('V71', k, v)
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('V71 SAVED', OUT)


main()
