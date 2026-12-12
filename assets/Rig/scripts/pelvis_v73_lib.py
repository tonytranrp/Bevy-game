"""Round-4 (v7.3) building blocks for pelvis_v73.py (Blender 5.3). Import only (no side effects).

- hip_housing(): a spherical ball-joint housing about the hip pivot (radius R) on Pelvis. A sphere about the pivot
  maps onto itself under every hip rotation, and every hip part (cuff, thigh, ball) turns about that pivot, so a
  part never comes closer to the pivot than it was at rest: the housing cannot cross anything that stays outside R.
  Only the faces HIDDEN at rest are kept (a face from which a ray leaves the model is cut), so the rest look is
  unchanged; when the thigh swings, the opened gap shows the housing instead of the hollow / cap / ball.
- radial_rim_walls(): the cuff top rim wall rebuilt radially (from each rim vertex straight toward the pivot down to
  the housing radius): a smooth band whose inner edge always rides on the housing sphere (no zigzag fins).
"""

import math

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import pelvis_common as pc


def fib_dirs(n):
    out = []
    ga = math.pi * (3.0 - math.sqrt(5.0))
    for i in range(n):
        z = 1.0 - 2.0 * (i + 0.5) / n
        r = math.sqrt(max(0.0, 1.0 - z * z))
        out.append(Vector((r * math.cos(ga * i), r * math.sin(ga * i), z)))
    return out


def arm_objects():
    names = set()
    for cname in ('Arms_Left', 'Arms_Right'):
        col = bpy.data.collections.get(cname)
        if col:
            names |= {o.name for o in col.all_objects}
    return names


def scene_bvh(exclude=(), include_arms=False, near=None, reach=0.6):
    """BVH of every visible, rendered mesh at the CURRENT pose (evaluated), world space. NEAR (a point): only objects
    whose bounding box comes within REACH metres of it."""
    arms = set() if include_arms else arm_objects()
    dg = bpy.context.evaluated_depsgraph_get()
    verts, polys = [], []
    for ob in bpy.context.scene.objects:
        if ob.type != 'MESH' or ob.hide_render or not ob.visible_get() or ob.name.startswith('_'):
            continue
        if ob.name in arms or ob.name in exclude:
            continue
        if near is not None:
            bb = [ob.matrix_world @ Vector(c) for c in ob.bound_box]
            lo = Vector([min(p[i] for p in bb) for i in range(3)])
            hi = Vector([max(p[i] for p in bb) for i in range(3)])
            q = Vector([min(max(near[i], lo[i]), hi[i]) for i in range(3)])
            if (q - near).length > reach:
                continue
        ev = ob.evaluated_get(dg)
        me = ev.to_mesh()
        mw = ob.matrix_world
        off = len(verts)
        verts += [mw @ v.co for v in me.vertices]
        polys += [tuple(i + off for i in p.vertices) for p in me.polygons]
        ev.to_mesh_clear()
    return BVHTree.FromPolygons(verts, polys)


def visible_faces(bm, mw, tree, ndirs=96, reach=3.0):
    """Indices of faces of BM (object matrix MW) from which a ray (hemisphere around the outward face normal) leaves
    the model without a hit within REACH metres."""
    dirs = fib_dirs(ndirs)
    nm = mw.to_3x3().inverted().transposed()
    out = set()
    bm.faces.ensure_lookup_table()
    for f in bm.faces:
        c = mw @ f.calc_center_median()
        n = (nm @ f.normal).normalized()
        for d in dirs:
            if d.dot(n) <= 0.05:
                continue
            if tree.ray_cast(c + n * 2e-4, d, reach)[0] is None:
                out.add(f.index)
                break
    return out


def hip_housing(arm, side, radius, segments=160, rings=80, name=None, ndirs=96):
    """Builds <Side>_Hip_Housing (Pelvis): the sphere of RADIUS about the hip pivot, pole on the flex axis, minus
    every face visible at rest. Returns the object (None if nothing stays hidden)."""
    s = side[0]
    sd = 'Left' if s == 'L' else 'Right'
    name = name or f'{sd}_Hip_Housing'
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old, do_unlink=True)
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    axes, pivot = pc.hip_axes_world(s, arm)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segments, v_segments=rings, radius=radius, calc_uvs=False)
    # pole (local Z) onto the flex axis, outward (lateral)
    ax = axes['Hip_Flex']
    if ax.x * (1 if s == 'L' else -1) < 0:
        ax = -ax
    rot = Vector((0, 0, 1)).rotation_difference(ax).to_matrix().to_4x4()
    mw = Matrix.Translation(pivot) @ rot
    tree = scene_bvh()
    vis = visible_faces(bm, mw, tree, ndirs=ndirs)
    bm.faces.ensure_lookup_table()
    n0 = len(bm.faces)
    bmesh.ops.delete(bm, geom=[bm.faces[i] for i in vis], context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    # drop small islands (specks hidden between parts)
    islands = []
    seen = set()
    for f in bm.faces:
        if f in seen:
            continue
        stack, isl = [f], []
        seen.add(f)
        while stack:
            g = stack.pop()
            isl.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h not in seen:
                        seen.add(h)
                        stack.append(h)
        islands.append(isl)
    small = [f for isl in islands if len(isl) < 40 for f in isl]
    if small:
        bmesh.ops.delete(bm, geom=small, context='FACES')
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    if not bm.faces:
        bm.free()
        return None
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.transform(mw)  # world coordinates; the object sits at the origin, parented to the Pelvis bone below
    me.shade_smooth()
    ob = bpy.data.objects.new(name, me)
    col = bpy.data.collections.get('Legs_Accessories') or bpy.context.scene.collection
    col.objects.link(ob)
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = 'Pelvis'
    bpy.context.view_layer.update()
    ob.matrix_world = Matrix.Identity(4)
    me.transform(Matrix.Identity(4))
    print(f'V73 housing {name}: R {radius * 1000:.1f} mm, kept {len(me.polygons)} of {n0} faces '
          f'({len(islands)} islands, {len(small)} small faces dropped)', flush=True)
    return ob


C0_PLANES = {'L': (Vector((0.06, 0.0, -0.015)), Vector((0.481919, 0.0, -0.876216))),
             'R': (Vector((-0.06, 0.0, -0.015)), Vector((-0.481919, 0.0, -0.876216)))}


def rim_loop(ob, s, band=0.006):
    """Ordered world points (and the BMVert indices) of the cuff's top border loop (the loop on the C0 plane)."""
    from pelvis_v73_edges import loops_of
    p0, n0 = C0_PLANES[s]
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    mw = ob.matrix_world
    best = None
    for lp in loops_of(bm):
        pts = [mw @ v.co for v in lp]
        if all(abs((p - p0).dot(n0)) < band for p in pts) and (best is None or len(lp) > len(best[0])):
            best = (pts, [v.index for v in lp])
    bm.free()
    return best


def radial_rim_walls(arm, side, r_housing, r_ball, name=None, clearance=-0.0006, gap=0.0003, every=2):
    """<Side>_01_Hip_Rim_Wall (Hip_Rot): from every vertex of the cuff top rim straight toward the hip pivot, down to
    r_housing - clearance where the rim lies outside the housing, else to r_ball - clearance (onto the ball; the
    default clearance -0.6 mm stops the wall just OUTSIDE the sphere: no crossing line, a sub-pixel radial slit that
    only shows the same sphere behind it).
    Double-sided (a twin 0.3 mm behind, reversed). Inner edge always inside a sphere about the pivot, which every
    hip rotation maps onto itself: the wall never crosses the housing or the ball."""
    s = side[0]
    sd = 'Left' if s == 'L' else 'Right'
    name = name or f'{sd}_01_Hip_Rim_Wall'
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old, do_unlink=True)
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    _, pivot = pc.hip_axes_world(s, arm)
    pts, _ = rim_loop(bpy.data.objects[f'{sd}_01_Hip'], s)
    pts = pts[::every]  # budget: every 2nd rim vertex (chord error ~0.3 mm, under the 2-3.5 mm rim tuck)
    # inner radius: into the housing where the rim lies outside it, into the ball where it does not; blended over
    # 10 mm of rim distance and averaged along the loop (+-8 vertices), so the wall depth never jumps (no comb teeth)
    ds = [(p - pivot).length for p in pts]
    raw = []
    for d in ds:
        t = min(1.0, max(0.0, (d - (r_housing - 0.006)) / 0.010))
        t = t * t * (3.0 - 2.0 * t)
        raw.append((r_ball + (r_housing - r_ball) * t) - clearance)
    n = len(pts)
    rs = [sum(raw[(i + k) % n] for k in range(-8, 9)) / 17.0 for i in range(n)]
    inner = [pivot + (p - pivot) * (min(r, d - 0.001) / d) for p, d, r in zip(pts, ds, rs)]
    bm = bmesh.new()
    vo = [bm.verts.new(p) for p in pts]
    vi = [bm.verts.new(p) for p in inner]
    n = len(pts)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((vo[i], vo[j], vi[j], vi[i]))
    bm.normal_update()
    # twin, reversed, offset by GAP along the face normal
    faces = list(bm.faces)
    geom = bmesh.ops.duplicate(bm, geom=faces)
    dup_faces = [g for g in geom['geom'] if isinstance(g, bmesh.types.BMFace)]
    bmesh.ops.reverse_faces(bm, faces=dup_faces)
    bm.normal_update()
    for f in dup_faces:
        for v in f.verts:
            v.co += f.normal * gap
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.shade_smooth()
    me.set_sharp_from_angle(angle=math.radians(40.0))
    ob = bpy.data.objects.new(name, me)
    col = bpy.data.collections.get('Legs_' + sd) or bpy.context.scene.collection
    col.objects.link(ob)
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = f'Hip_Rot.{s}'
    bpy.context.view_layer.update()
    ob.matrix_world = Matrix.Identity(4)
    print(f'V73 rim wall {name}: {n} rim vertices, {len(me.polygons)} faces', flush=True)
    return ob


def delete_faces_near_plane(ob, s, band):
    """Deletes the faces of OB whose centre lies within BAND of the side's C0 plane (rest, world)."""
    p0, n0 = C0_PLANES[s]
    mw = ob.matrix_world
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    kill = [f for f in bm.faces if abs((mw @ f.calc_center_median() - p0).dot(n0)) < band]
    bmesh.ops.delete(bm, geom=kill, context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(ob.data)
    bm.free()
    print(f'V73 deleted {len(kill)} faces of {ob.name} within {band * 1000:.0f} mm of C0', flush=True)
    return len(kill)


def eye_points(arm, n_fib=160):
    """Camera eyes used for the 'visible at rest' test: the verifier's GAME (24) and CLOSE (16) eyes plus N_FIB
    eyes on a 1.4 m sphere around the Pelvis bone (every direction, below included)."""
    eyes = []
    for pitch in (-10, 10, 35):
        for yaw in range(0, 360, 45):
            eyes.append(pc.view_eye(pc.GAME_TARGET, pc.GAME_DIST, yaw, pitch))
    for pitch in (-10, 10):
        for yaw in range(0, 360, 45):
            eyes.append(pc.view_eye(pc.GAME_TARGET, pc.CLOSE_DIST, yaw, pitch))
    head = arm.matrix_world @ arm.pose.bones['Pelvis'].head
    eyes += [head + d * 1.4 for d in fib_dirs(n_fib)]
    return eyes


def cut_by_field(bm, field, level=0.5):
    """Cuts the (triangulated) mesh along the iso-line FIELD = LEVEL (per-vertex dict BMVert -> value) and deletes the
    part below it: a smooth, piecewise-linear border instead of whole-face steps."""
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    f = dict(field)
    new = []
    for e in list(bm.edges):
        a, b = e.verts
        fa, fb = f[a], f[b]
        if (fa - level) * (fb - level) < 0:
            t = (level - fa) / (fb - fa)
            ne, nv = bmesh.utils.edge_split(e, a, t)
            f[nv] = level
            new.append(nv)
    newset = set(new)
    for face in list(bm.faces):
        vs = [v for v in face.verts if v in newset]
        if len(vs) == 2 and not bm.edges.get(vs):
            try:
                bmesh.utils.face_split(face, vs[0], vs[1])
            except ValueError:
                pass
    kill = [face for face in bm.faces if sum(f[v] for v in face.verts) / len(face.verts) <= level + 1e-9]
    bmesh.ops.delete(bm, geom=kill, context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    return len(new)


def hip_housing_smooth(arm, side, radius, segments=192, rings=96, name=None, smooth_iter=4, n_fib=160,
                       min_island=60):
    """<Side>_Hip_Housing (Pelvis), v2: the sphere of RADIUS about the hip pivot, kept where it is UNDER the rest
    armour (a radial ray from the pivot through the point meets armour beyond it) and seen from no camera eye at
    rest; the 0/1 field is smoothed over the sphere and cut along its 0.5 iso-line (smooth border)."""
    s = side[0]
    sd = 'Left' if s == 'L' else 'Right'
    name = name or f'{sd}_Hip_Housing'
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old, do_unlink=True)
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    axes, pivot = pc.hip_axes_world(s, arm)
    ax = axes['Hip_Flex']
    if ax.x * (1 if s == 'L' else -1) < 0:
        ax = -ax
    rot = Vector((0, 0, 1)).rotation_difference(ax).to_matrix().to_4x4()
    mw = Matrix.Translation(pivot) @ rot
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segments, v_segments=rings, radius=radius, calc_uvs=False)
    bmesh.ops.transform(bm, matrix=mw, verts=bm.verts)
    tree = scene_bvh()
    eyes = eye_points(arm, n_fib)
    field = {}
    n_cov = n_vis = 0
    for v in bm.verts:
        p = v.co.copy()
        u = (p - pivot).normalized()
        covered = tree.ray_cast(p + u * 2e-4, u, 0.6)[0] is not None
        vis = False
        if covered:
            n_cov += 1
            for e in eyes:
                d = e - p
                if d.dot(u) <= 0:
                    continue
                dist = d.length
                if tree.ray_cast(p + u * 2e-4, d / dist, dist)[0] is None:
                    vis = True
                    n_vis += 1
                    break
        field[v] = 1.0 if covered and not vis else 0.0
    for _ in range(smooth_iter):
        nf = {}
        for v in bm.verts:
            nb = [e.other_vert(v) for e in v.link_edges]
            nf[v] = 0.5 * field[v] + 0.5 * sum(field[w] for w in nb) / max(len(nb), 1)
        field = nf
    n_new = cut_by_field(bm, field)
    # drop small islands
    seen, small = set(), []
    for fc in bm.faces:
        if fc in seen:
            continue
        stack, isl = [fc], []
        seen.add(fc)
        while stack:
            g = stack.pop()
            isl.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h not in seen:
                        seen.add(h)
                        stack.append(h)
        if len(isl) < min_island:
            small += isl
    if small:
        bmesh.ops.delete(bm, geom=small, context='FACES')
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    # exact sphere normals: smooth shading of a sphere about the pivot
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.shade_smooth()
    ob = bpy.data.objects.new(name, me)
    col = bpy.data.collections.get('Legs_Accessories') or bpy.context.scene.collection
    col.objects.link(ob)
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = 'Pelvis'
    bpy.context.view_layer.update()
    ob.matrix_world = Matrix.Identity(4)
    print(f'V73 housing {name}: R {radius * 1000:.1f} mm, {len(me.polygons)} faces kept (covered verts {n_cov}, '
          f'seen at rest {n_vis}, {n_new} border cuts, {len(small)} island faces dropped)', flush=True)
    return ob


HOUSING_POSES = [(f, 0, 0) for f in (-25, -10, 15, 30, 45, 60, 75, 90, 110)] + \
    [(0, a, 0) for a in (-15, 15, 35)] + [(0, 0, r) for r in (-30, -15, 15, 30)] + \
    [(60, 20, 0), (90, 0, 20), (60, 0, -20), (30, -15, 0), (45, 25, 15), (100, 10, -15)]


def seen_from_eyes(p, u, eyes, tree):
    for e in eyes:
        d = e - p
        if d.dot(u) <= 0:
            continue
        dist = d.length
        if tree.ray_cast(p + u * 2e-4, d / dist, dist)[0] is None:
            return True
    return False


def hip_housing_exposed(arm, side, radius, segments=128, rings=64, name=None, poses=None, n_fib=120, dilate=2,
                        smooth_iter=3, min_island=60, both_legs=True, cuff_clear=0.002):
    """<Side>_Hip_Housing (Pelvis), v3: the sphere of RADIUS about the hip pivot, kept only where it is hidden at rest
    (under the armour radially and seen from no eye) AND seen from some eye in at least one of POSES (a gap the hip
    motion opens): the minimal housing that fills every opened gap. The 0/1 field is dilated by DILATE vertex rings
    (its border then lies where no pose sees it), smoothed and cut on its 0.5 iso-line (smooth border)."""
    s = side[0]
    sd = 'Left' if s == 'L' else 'Right'
    name = name or f'{sd}_Hip_Housing'
    poses = poses or HOUSING_POSES
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old, do_unlink=True)
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    axes, pivot = pc.hip_axes_world(s, arm)
    ax = axes['Hip_Flex']
    if ax.x * (1 if s == 'L' else -1) < 0:
        ax = -ax
    rot = Vector((0, 0, 1)).rotation_difference(ax).to_matrix().to_4x4()
    mw = Matrix.Translation(pivot) @ rot
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segments, v_segments=rings, radius=radius, calc_uvs=False)
    bmesh.ops.transform(bm, matrix=mw, verts=bm.verts)
    verts = list(bm.verts)
    pos = [v.co.copy() for v in verts]
    dirs_u = [(p - pivot).normalized() for p in pos]
    tree = scene_bvh(near=pivot)
    eyes = eye_points(arm, n_fib)
    cand = []
    for i, (p, u) in enumerate(zip(pos, dirs_u)):
        if tree.ray_cast(p + u * 2e-4, u, 0.6)[0] is None:
            continue  # not under the armour: outside the body
        if seen_from_eyes(p, u, eyes, tree):
            continue  # seen at rest
        cand.append(i)
    # parts that move against the housing and come inside R somewhere (cuff, thigh, window cups, stator, side plate...):
    # a candidate that one of them passes within CLEAR of, in a dense pose sweep, is dropped (no crossing at all)
    # round-4 v7.3f: the cuff / thigh shells themselves are tested with CUFF_CLEAR on the flex sweep only (the motion
    # of the cycles); the hardware near the motor (stator, rotor, bezel, window cups) and the plates with 7 mm on the
    # full sweep (v7.3e tested everything with 7 mm: 797 of 838 candidates blocked, no housing left)
    shells = {f'{sd}_01_Hip', f'{sd}_02_Thigh', f'{sd}_Thigh_Strap', f'{sd}_Thigh_Pouch'}
    movers = [o for o in bpy.context.scene.objects if o.type == 'MESH' and o.visible_get() and not o.hide_render
              and o.parent == arm and o.parent_type == 'BONE' and o.parent_bone.endswith('.' + s)
              and not o.name.endswith('_Rim_Wall') and o.name not in shells]
    cuffs = [o for o in bpy.context.scene.objects if o.type == 'MESH' and o.visible_get() and o.name in shells]
    clear = 0.007  # > half a 10.7 mm sphere cell: a part passing between vertices is caught too
    blocked = set()
    sweep = [(f, 0, 0) for f in range(-25, 111, 5)] + [(0, a, 0) for a in range(-15, 36, 5)] + \
        [(0, 0, r) for r in range(-30, 31, 5)] + list(poses)
    dg = bpy.context.evaluated_depsgraph_get()

    def mover_tree(objs):
        vv, pp = [], []
        for o in objs:
            ev = o.evaluated_get(dg)
            me = ev.to_mesh()
            mwo = o.matrix_world
            off = len(vv)
            vv += [mwo @ v.co for v in me.vertices]
            pp += [tuple(i + off for i in pl.vertices) for pl in me.polygons]
            ev.to_mesh_clear()
        return BVHTree.FromPolygons(vv, pp)
    for (f, a, r) in sweep:
        pc.clear_pose(arm)
        pc.set_hip(s, f, a, r, arm)
        pc.apply_followers(arm)
        bpy.context.view_layer.update()
        trees = [(mover_tree(movers), clear)]
        if a == 0 and r == 0 and f != 0:
            trees.append((mover_tree(cuffs), cuff_clear))
        for i in cand:
            if i in blocked:
                continue
            for mt, cl in trees:
                if mt.find_nearest(pos[i], cl)[0] is not None:
                    blocked.add(i)
                    break
    print(f'V73 housing {sd}: {len(blocked)} of {len(cand)} candidates blocked by moving parts within '
          f'{clear * 1000:.0f} mm ({len(movers)} movers, {len(sweep)} poses)', flush=True)
    cand = [i for i in cand if i not in blocked]
    exposed = set()
    for (f, a, r) in poses:
        pc.clear_pose(arm)
        for sx in (('L', 'R') if both_legs else (s,)):
            pc.set_hip(sx, f, a, r, arm)
        pc.apply_followers(arm)
        bpy.context.view_layer.update()
        tr = scene_bvh(near=pivot)
        n0 = len(exposed)
        for i in cand:
            if i not in exposed and seen_from_eyes(pos[i], dirs_u[i], eyes, tr):
                exposed.add(i)
        print(f'V73 housing {sd} pose f{f} a{a} r{r}: +{len(exposed) - n0} exposed (total {len(exposed)})', flush=True)
    pc.clear_pose(arm)
    pc.apply_followers(arm)
    bpy.context.view_layer.update()
    keep = set(exposed)
    candset = set(cand)
    index = {v: i for i, v in enumerate(verts)}
    for _ in range(dilate):
        add = set()
        for i in keep:
            for e in verts[i].link_edges:
                j = index[e.other_vert(verts[i])]
                if j in candset:
                    add.add(j)
        keep |= add
    field = {v: (1.0 if i in keep else 0.0) for i, v in enumerate(verts)}
    for _ in range(smooth_iter):
        nf = {}
        for v in bm.verts:
            nb = [e.other_vert(v) for e in v.link_edges]
            nf[v] = 0.5 * field[v] + 0.5 * sum(field[w] for w in nb) / max(len(nb), 1)
        field = nf
    n_new = cut_by_field(bm, field)
    seen, small = set(), []
    for fc in bm.faces:
        if fc in seen:
            continue
        stack, isl = [fc], []
        seen.add(fc)
        while stack:
            g = stack.pop()
            isl.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h not in seen:
                        seen.add(h)
                        stack.append(h)
        if len(isl) < min_island:
            small += isl
    if small:
        bmesh.ops.delete(bm, geom=small, context='FACES')
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    if not bm.faces:
        bm.free()
        print(f'V73 housing {name}: nothing exposed', flush=True)
        return None
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.shade_smooth()
    me.normals_split_custom_set([(me.vertices[lp.vertex_index].co - pivot).normalized() for lp in me.loops])
    ob = bpy.data.objects.new(name, me)
    col = bpy.data.collections.get('Legs_Accessories') or bpy.context.scene.collection
    col.objects.link(ob)
    ob.parent = arm
    ob.parent_type = 'BONE'
    ob.parent_bone = 'Pelvis'
    bpy.context.view_layer.update()
    ob.matrix_world = Matrix.Identity(4)
    print(f'V73 housing {name}: R {radius * 1000:.1f} mm, {len(me.polygons)} faces ({len(cand)} hidden candidates, '
          f'{len(exposed)} exposed, {len(keep)} after dilation, {n_new} border cuts, {len(small)} island faces dropped)',
          flush=True)
    return ob


NEW_SUFFIXES = ('_Fill', '_Skin', '_Hip_Cap', '_Hip_Ball', '_Hip_Motor_Bezel', '_Hip_Motor_Stator', '_Hip_Motor_Rotor',
                '_Window_Fill', '_Inner_Skin', '_Hip_Housing', '_Rim_Wall', '_Pouch_Mount')


def smooth_normals(ob, radius=0.006):
    """Custom split normals = area-weighted face normals averaged over RADIUS (same-facing neighbours only, so the
    reversed twin of a double-sided sheet stays apart): a thin wall with a zigzag edge shades as one smooth band."""
    from mathutils.kdtree import KDTree
    me = ob.data
    n = len(me.vertices)
    co = [v.co.copy() for v in me.vertices]
    vn = [Vector() for _ in range(n)]
    for p in me.polygons:
        for vi in p.vertices:
            vn[vi] += p.normal * p.area
    kd = KDTree(n)
    for i, c in enumerate(co):
        kd.insert(c, i)
    kd.balance()
    out = []
    for i, c in enumerate(co):
        ref = vn[i].normalized() if vn[i].length > 0 else Vector((0, 0, 1))
        acc = Vector()
        for _, j, d in kd.find_range(c, radius):
            if vn[j].length > 0 and vn[j].dot(ref) > 0:
                acc += vn[j].normalized() * (1.0 - d / radius)
        out.append(acc.normalized() if acc.length > 0 else ref)
    loopn = []
    for p in me.polygons:
        pass
    loopn = [out[lp.vertex_index] for lp in me.loops]
    for p in me.polygons:
        for li in p.loop_indices:
            if loopn[li].dot(p.normal) < 0:
                loopn[li] = -loopn[li]
    me.shade_smooth()
    me.normals_split_custom_set(loopn)


CULL_POSES = [(0, 0, 0)] + HOUSING_POSES


def cull_unseen(arm, names, poses=None, n_fib=60, dilate=2, both_legs=True):
    """Budget: deletes the faces of the inner surfaces NAMES (plate skins, inner shells) that no camera eye sees in
    any of POSES (every leg posed alike, followers applied; a face is seen when the segment from its centre to an eye
    is free, either side). The seen set is grown by DILATE face rings first, so the cut edge lies where nothing looks.
    Returns {name: (before, after)}."""
    poses = poses or CULL_POSES
    eyes = eye_points(arm, n_fib)
    obs = [bpy.data.objects[n] for n in names if n in bpy.data.objects]
    seen = {ob.name: set() for ob in obs}
    local = {}
    for ob in obs:
        me = ob.data
        local[ob.name] = [p.center.copy() for p in me.polygons]
    for (f, a, r) in poses:
        pc.clear_pose(arm)
        for sx in (('L', 'R') if both_legs else ('L',)):
            pc.set_hip(sx, f, a, r, arm)
        pc.apply_followers(arm)
        bpy.context.view_layer.update()
        tree = scene_bvh(near=Vector((0.0, 0.0, 0.0)), reach=0.7)
        for ob in obs:
            mw = ob.matrix_world
            s = seen[ob.name]
            for i, c in enumerate(local[ob.name]):
                if i in s:
                    continue
                p = mw @ c
                for e in eyes:
                    d = e - p
                    dist = d.length
                    d /= dist
                    if tree.ray_cast(p + d * 3e-4, d, dist)[0] is None:
                        s.add(i)
                        break
        print(f'V73 cull pose f{f} a{a} r{r}: ' + ', '.join(f'{n} {len(s)}' for n, s in seen.items()), flush=True)
    pc.clear_pose(arm)
    pc.apply_followers(arm)
    bpy.context.view_layer.update()
    out = {}
    for ob in obs:
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.faces.ensure_lookup_table()
        keep = {bm.faces[i] for i in seen[ob.name]}
        for _ in range(dilate):
            grow = set()
            for fc in keep:
                for v in fc.verts:
                    grow.update(v.link_faces)
            keep |= grow
        n0 = len(bm.faces)
        bmesh.ops.delete(bm, geom=[fc for fc in bm.faces if fc not in keep], context='FACES')
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
        bm.to_mesh(ob.data)
        out[ob.name] = (n0, len(bm.faces))
        bm.free()
        print(f'V73 cull {ob.name}: {n0} -> {out[ob.name][1]} faces (seen {len(seen[ob.name])}, dilated {dilate})',
              flush=True)
    return out
