"""v7.3 pelvis polish (round 4, 2026-12-11), on the v7.2 blend (headless Blender 5.3; re-runnable from v7.2):

    blender -b Sentinel_Rig.blend --python pelvis_v73.py -- OUT.blend [--steps a,b,..] [--r-housing 0.082]
        [--housing-res 48,24] [--wall-smooth 12] [--stator-tris N]

then `pelvis_bake.py OUT.blend K.json --step 0.25`, exports, JSON, golden, LODs (LOG round 4 has the chain).
FINAL v7.3 = the default steps `clean,pouchcap` (stators keep 4,699 tris). The other steps are the measured and
REJECTED experiments of round 4 (LOG "B2"), kept runnable so the numbers can be reproduced:
`rim,housing,tex` (ball-joint housing: crossing x3-4), `borders,walls` (smoothing: see-through +9-16 px),
`budget` (unseen-face culling: saves ~1k only), `--stator-tris 3900`.
Steps, in this order; defect ids of LOG "Round 4 - B1 defect table":
- clean   (D-EXP, D7): stators and cuff caps: loose vertices and zero-area faces deleted (the exporter dropped them,
           so the glb <-> blend vertex check read 5 mm); the stators collapse 4,699 -> 3,900 tris (UV seams kept) so
           the whole new pelvis set fits the 80k budget with the housings and rim walls.
- rim     (D1): the cuff top cap (`<S>_01_Hip_Cap`, a planar annulus on the C0 cut) and the rim part of
           `<S>_01_Hip_Fill` are replaced by a RADIAL rim wall (`<S>_01_Hip_Rim_Wall`, Hip_Rot): from every rim
           vertex straight toward the hip pivot, into the housing or the ball (pelvis_v73_lib.radial_rim_walls).
- housing (D1, D3): `<S>_Hip_Housing` (Pelvis), a ball-joint housing on the sphere of radius R about the hip pivot,
           kept only where it is hidden at rest and seen in some hip pose: every gap the thigh opens behind / below /
           inside the hip shows a smooth armour dome instead of the hollow, the planar cap or the faceted ball.
           A sphere about the pivot is invariant under every hip rotation: it can only meet parts that come inside R.
- borders (D1b, D8): the whole-face zigzag of the moving plates' borders (25 turns > 35 deg per 10 cm) is smoothed:
           each border loop is Laplace-smoothed along itself, every border vertex moves toward its smoothed place
           projected back onto the plate surface, at most 1.5 mm and 0.45 x its shortest edge (an intended outline
           change inside the grooves; the 2.5 mm tucks under the neighbours cover it at rest); the border walls'
           top vertices move with it.
- walls   (D1b): the bottom edge of the moving plates' border walls (`<S>_Hip_Plate_*_Fill`) is smoothed along the
           loop (the whole-face border zigzag gave a saw-tooth bottom edge: the "comb teeth"), the plate skin border
           follows it, and the walls get smooth normals (averaged over 6 mm).
- tex     : housing and rim walls take the cuff armour material with mirrored tiles of its plain patch (as v7.2's ball).
- budget  (D7): faces of the plate skins and the belt / centre inner shells that no camera eye sees in any sampled
           hip pose (rest + the housing pose set, both legs) are deleted after a 2-ring dilation of the seen set
           (culling unseen faces, not decimation: R8).
- pouchcap (D2): the right cuff / thigh carry a raised pouch-mount face (a planar cut, normal ~-X, 11 mm proud of the
           mirrored left surface) whose UVs were collapsed onto one dark texel; v7 moved the pouch 45 mm down, so its
           top 42 mm show as a flat black panel in every pose. Its faces get planar UVs into mirrored tiles of the
           cuff's plain armour patch at the armour texel density (same material, no new maps).
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402
import pelvis_v72 as v72  # noqa: E402
import pelvis_v73_lib as lib  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:] if __name__ == '__main__' and '--' in sys.argv else []
SIDES = (('L', 'Left'), ('R', 'Right'))
ALL_STEPS = ['clean', 'rim', 'housing', 'borders', 'walls', 'tex', 'pouchcap', 'budget']
FINAL_STEPS = ['clean', 'pouchcap']
CULL = ['<S>_Hip_Plate_Side_Skin', '<S>_Hip_Plate_Back_Skin', 'Pelvis_Belt_Inner_Skin', 'Pelvis_Centre_Inner_Skin']
POUCH_CAP_N = Vector((-0.9959, 0.0200, 0.0880))  # rest normal of the right pouch-mount face (world)
POUCH_CAP_D = 0.191  # its plane: p . n = d


def opt(name, default):
    return ARGS[ARGS.index(name) + 1] if name in ARGS else default


def tri_count(ob):
    return sum(len(p.vertices) - 2 for p in ob.data.polygons)


def clean(names):
    for n in names:
        ob = bpy.data.objects.get(n)
        if ob is None:
            continue
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        n0v, n0f = len(bm.verts), len(bm.faces)
        bmesh.ops.dissolve_degenerate(bm, dist=1e-7, edges=bm.edges[:])
        bad = [f for f in bm.faces if f.calc_area() < 1e-12]
        bmesh.ops.delete(bm, geom=bad, context='FACES')
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
        bm.to_mesh(ob.data)
        print(f'V73 clean {n}: verts {n0v} -> {len(bm.verts)}, faces {n0f} -> {len(bm.faces)}', flush=True)
        bm.free()


def stator_budget(target):
    """D7 (80k total): the stators (4,699 tris, mostly hidden behind their window) collapse to TARGET (UV seams kept),
    as v7.2 did from 17,125 to 4,700; then hard-surface normals again (smooth, sharp above 30 deg)."""
    for _, sd in SIDES:
        st = bpy.data.objects.get(f'{sd}_Hip_Motor_Stator')
        if st is None or tri_count(st) <= target:
            continue
        n0 = tri_count(st)
        mod = st.modifiers.new('_decimate', 'DECIMATE')
        mod.decimate_type = 'COLLAPSE'
        mod.ratio = target / n0
        mod.delimit = {'UV'}
        mod.use_collapse_triangulate = True
        dg = bpy.context.evaluated_depsgraph_get()
        dg.update()
        new = bpy.data.meshes.new_from_object(st.evaluated_get(dg))
        old = st.data
        st.modifiers.remove(mod)
        st.data = new
        new.name = old.name
        if old.users == 0:
            bpy.data.meshes.remove(old)
        st.data.shade_smooth()
        st.data.set_sharp_from_angle(angle=math.radians(30.0))
        print(f'V73 stator budget {st.name}: {n0} -> {tri_count(st)} tris', flush=True)


def ball_radius(side):
    ob = bpy.data.objects[f'{side}_Hip_Ball']
    pts = [ob.matrix_world @ v.co for v in ob.data.vertices]
    c = sum(pts, Vector()) / len(pts)
    return sum((p - c).length for p in pts) / len(pts)


def rim(arm, r_housing):
    for s, side in SIDES:
        cap = bpy.data.objects.get(f'{side}_01_Hip_Cap')
        if cap:
            print(f'V73 rim: deleted {cap.name} ({tri_count(cap)} tris)', flush=True)
            bpy.data.objects.remove(cap, do_unlink=True)
        fill = bpy.data.objects.get(f'{side}_01_Hip_Fill')
        if fill:
            lib.delete_faces_near_plane(fill, s, 0.006)
        lib.radial_rim_walls(arm, side, r_housing, ball_radius(side) - 0.0005)


def housing(arm, r_housing, res):
    for s, side in SIDES:
        lib.hip_housing_exposed(arm, side, r_housing, segments=res[0], rings=res[1])


def smooth_borders(iters=8, cap=0.0015):
    from mathutils.bvhtree import BVHTree
    from pelvis_v73_edges import loops_of
    for s, side in SIDES:
        for kind in ('Side', 'Back'):
            plate = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}')
            wall = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}_Fill')
            if plate is None:
                continue
            mw = plate.matrix_world
            mwi = mw.inverted()
            me = plate.data
            tree = BVHTree.FromPolygons([mw @ v.co for v in me.vertices], [tuple(p.vertices) for p in me.polygons])
            bm = bmesh.new()
            bm.from_mesh(me)
            moves = {}
            for lp in loops_of(bm):
                pts = [mw @ v.co for v in lp]
                n = len(pts)
                if n < 8:
                    continue
                sm = list(pts)
                for _ in range(iters):
                    sm = [sm[i] * 0.5 + (sm[i - 1] + sm[(i + 1) % n]) * 0.25 for i in range(n)]
                for v, p, q in zip(lp, pts, sm):
                    t = tree.find_nearest(q)[0] or q
                    d = t - p
                    lim = min(cap, 0.45 * min(e.calc_length() for e in v.link_edges))
                    if d.length > lim:
                        d = d * (lim / d.length)
                    moves[v.index] = (p, d)
            for i, (p, d) in moves.items():
                bm.verts.ensure_lookup_table()
                bm.verts[i].co = mwi @ (p + d)
            bm.to_mesh(me)
            bm.free()
            nw = 0
            if wall is not None and moves:
                kd = KDTree(len(moves))
                old = list(moves.values())
                for j, (p, d) in enumerate(old):
                    kd.insert(p, j)
                kd.balance()
                wm = wall.matrix_world
                wmi = wm.inverted()
                for v in wall.data.vertices:
                    w = wm @ v.co
                    co, j, dist = kd.find(w)
                    if dist < 0.0006:
                        v.co = wmi @ (w + old[j][1])
                        nw += 1
            ds = sorted(d.length for _, d in moves.values())
            print(f'V73 borders {plate.name}: {len(moves)} border vertices, move median {ds[len(ds) // 2] * 1000:.2f} '
                  f'max {ds[-1] * 1000:.2f} mm; {nw} wall vertices carried', flush=True)


def smooth_walls(iters):
    """Laplacian smoothing of the wall bottom loop (wall vertices away from the plate border), along the loop only;
    the skin vertices that sat on the old bottom loop move with it; smooth custom normals on the wall."""
    for s, side in SIDES:
        for kind in ('Side', 'Back'):
            plate = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}')
            wall = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}_Fill')
            skin = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}_Skin')
            if plate is None or wall is None:
                continue
            pm = plate.matrix_world
            pbm = bmesh.new()
            pbm.from_mesh(plate.data)
            border = [pm @ v.co for v in pbm.verts if any(e.is_boundary for e in v.link_edges)]
            pbm.free()
            kd = KDTree(len(border))
            for i, p in enumerate(border):
                kd.insert(p, i)
            kd.balance()
            wm = wall.matrix_world
            wmi = wm.inverted()
            bm = bmesh.new()
            bm.from_mesh(wall.data)
            inner = [v for v in bm.verts if kd.find(wm @ v.co)[2] > 0.0008]
            inner_set = set(inner)
            old = {v: wm @ v.co for v in inner}
            pos = dict(old)
            for _ in range(iters):
                new = {}
                for v in inner:
                    nb = [e.other_vert(v) for e in v.link_edges if e.other_vert(v) in inner_set]
                    if len(nb) < 2:
                        new[v] = pos[v]
                        continue
                    avg = sum((pos[w] for w in nb), Vector()) / len(nb)
                    new[v] = pos[v] + (avg - pos[v]) * 0.5
                pos = new
            moved = [(old[v] - pos[v]).length for v in inner]
            for v in inner:
                v.co = wmi @ pos[v]
            bm.to_mesh(wall.data)
            bm.free()
            # the skin border sat on the old bottom loop: carry it along
            nskin = 0
            if skin is not None:
                okd = KDTree(len(inner))
                olds = [old[v] for v in inner]
                news = [pos[v] for v in inner]
                for i, p in enumerate(olds):
                    okd.insert(p, i)
                okd.balance()
                sm = skin.matrix_world
                smi = sm.inverted()
                for v in skin.data.vertices:
                    w = sm @ v.co
                    co, i, d = okd.find(w)
                    if d < 0.0006:
                        v.co = smi @ (w + (news[i] - olds[i]))
                        nskin += 1
            lib.smooth_normals(wall, 0.006)
            print(f'V73 walls {wall.name}: {len(inner)} bottom vertices smoothed (max move {max(moved) * 1000:.2f} mm, '
                  f'median {sorted(moved)[len(moved) // 2] * 1000:.2f} mm), {nskin} skin vertices carried', flush=True)


def tex(arm, names):
    for s, side in SIDES:
        axes, piv = pc.hip_axes_world(s, arm)
        patch = v72.plain_patch(bpy.data.objects[f'{side}_01_Hip'])
        for n in names:
            ob = bpy.data.objects.get(f'{side}_{n}')
            if ob is None:
                continue
            uvs = v72.patch_uvs(ob, piv, axes['Hip_Flex'], patch)
            me = ob.data
            me.materials.clear()
            me.materials.append(patch[2])
            while len(me.uv_layers):
                me.uv_layers.remove(me.uv_layers[0])
            uvl = me.uv_layers.new(name='UVMap')
            for p in me.polygons:
                for li in p.loop_indices:
                    uvl.data[li].uv = uvs[me.loops[li].vertex_index]
            print(f'V73 tex {ob.name}: {len(me.polygons)} faces, {patch[2].name} plain patch tiles', flush=True)


def pouch_cap():
    patch = v72.plain_patch(bpy.data.objects['Right_01_Hip'])
    lo, side, mat, dens = patch
    n0 = POUCH_CAP_N.normalized()
    up = Vector((0.0, 0.0, 1.0))
    eu = (up - n0 * up.dot(n0)).normalized()
    ew = n0.cross(eu)
    for name in ('Right_01_Hip', 'Right_02_Thigh', 'Right_Thigh_Strap'):
        ob = bpy.data.objects.get(name)
        if ob is None:
            continue
        me = ob.data
        mw = ob.matrix_world
        uvl = me.uv_layers.active
        slot = next((i for i, m in enumerate(me.materials) if m == mat), None)
        n = 0
        for p in me.polygons:
            nn = (mw.to_3x3() @ p.normal).normalized()
            c = mw @ p.center
            if abs(nn.dot(n0)) < 0.999 or abs(c.dot(n0) - POUCH_CAP_D) > 0.002:
                continue
            if slot is not None:
                p.material_index = slot
            for li in p.loop_indices:
                q = mw @ me.vertices[me.loops[li].vertex_index].co
                uvl.data[li].uv = (lo.x + side * v72.tri_wave(q.dot(eu) * dens / side),
                                   lo.y + side * v72.tri_wave(q.dot(ew) * dens / side))
            n += 1
        print(f'V73 pouchcap {name}: {n} faces re-UVed (planar, plain patch tiles, {mat.name})', flush=True)


def main():
    out = ARGS[0]
    steps = opt('--steps', ','.join(FINAL_STEPS)).split(',')
    r_h = float(opt('--r-housing', '0.082'))
    res = tuple(int(x) for x in opt('--housing-res', '48,24').split(','))
    iters = int(opt('--wall-smooth', '12'))
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    if 'clean' in steps:
        clean([f'{sd}_{n}' for _, sd in SIDES for n in ('Hip_Motor_Stator', 'Hip_Motor_Rotor', '01_Hip_Cap')])
        stator_budget(int(opt('--stator-tris', '99999')))
    if 'rim' in steps:
        rim(arm, r_h)
    if 'housing' in steps:
        housing(arm, r_h, res)
    if 'borders' in steps:
        smooth_borders()
    if 'walls' in steps:
        smooth_walls(iters)
    if 'tex' in steps:
        tex(arm, ['Hip_Housing', '01_Hip_Rim_Wall'])
    if 'pouchcap' in steps:
        pouch_cap()
    if 'budget' in steps:
        names = sorted({n.replace('<S>', sd) for n in CULL for _, sd in SIDES})
        lib.cull_unseen(arm, names)
    pc.clear_pose(arm)
    new = [o for o in bpy.data.objects if o.type == 'MESH' and o.name.endswith(lib.NEW_SUFFIXES)
           and 'BACKUP' not in o.name and o.name in bpy.context.scene.objects]
    print('V73 new pelvis geometry', sum(tri_count(o) for o in new), 'tris over', len(new), 'objects:',
          {o.name: tri_count(o) for o in sorted(new, key=lambda o: -tri_count(o))[:8]}, flush=True)
    bpy.ops.wm.save_as_mainfile(filepath=out, compress=True)
    print('V73 SAVED', out)


if __name__ == '__main__':
    main()
