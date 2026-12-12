"""Pelvis verifier (headless Blender 5.3): crossings, see-through, grey caps and band stretch per pose.

    blender -b Sentinel_Rig.blend --python pelvis_verify.py -- OUT.csv TEST [TEST ...] [--k JSON] [--close]

TESTs: S_Hip_Flex.<L|R>[:a..b:step], S_Hip_Abd.<s>, S_Hip_Rot.<s> (one side posed, the other at rest),
Y_<Action> (every key of the action), P_rest. `--k '{"Hip_Plate_Back": [kf, ka, kr], ...}'` overrides the plate
follower factors of both sides (k search). `--close` also casts the CLOSE views (slower).
Round 4 additions (the old metrics are unchanged, so v6 -> v7.3 stay comparable):
- TEST `M_<L|R|B>:<flex>/<abd>/<rot>` = one combined hip pose (one side or both legs, anatomical degrees);
  `Y_<Action>:<stride>[:<half>]` with `half` = 1 also evaluates the half frames (bake error visible in the metric).
- depth_mm: per pose the deepest crossing (mm): for every new intersecting triangle pair, the vertices of one
  triangle that lie under the other object's surface (behind its nearest face), their distance to it; max over pairs
  (`depth_pair` names it). flips: triangles of skinned region meshes whose normal turned > 90 deg from rest.

Region = every visible mesh with a triangle inside the pelvis box (x +-0.32, y +-0.22, z -0.26..0.30 m, rest
space); the arms are excluded (they hang over the hips; same rule for before and after). Metrics per pose:
- cross: pixels whose first hit is a triangle of a pair of DIFFERENT objects (not moving as one rigid body) that
  intersect now but not at rest, and whose hit point lies within 3 mm of the other triangle (the visible crossing
  line, not the whole of a long triangle)
  (BVH overlap; GAME = 24 views at 3.5511 m, 50 deg, 1280 x 720, every pixel of the region's screen box; CLOSE =
  16 views at 1.4 m, every 2nd pixel in x and y, counts x 4). pairs: the top object pairs by pixels.
- back: first hit is a back face (looking into a hollow) and that triangle was not a back-face hit at rest (round 4:
  the rest baseline is cast at every pixel; before, CLOSE sampled the baseline on a shifted 2-px lattice, so ~1,800
  CLOSE px counted even at rest: the v7.1 / v7.2 CLOSE back numbers are that artefact)
  (round 4, cycles Y_: nor with the frame's pose and both hips at rest, so Root motion does not count)
  (v7.2: a triangle with a coincident opposite twin, i.e. a double-sided wall, never counts).
- grey: first hit has a flat untextured material (Joint_Metal_v3 / Joint_DarkMetal) inside the hip region.
- cap: first hit is a raw planar cut cap (leg cut planes C0 / pouch planes) that was not visible at rest.
- stretch: max |edge / rest - 1| over edges of skinned region meshes that move relative to each other (band).
- drum_miss (v7.2): per side, rays straight down the drum axis (from outside, current pose) onto a 1 mm grid over
  the drum face (radius DRUM_R); a sample whose first hit is not that side's stator / rotor and lies in front of the
  rotor face (an occluder) or that hits nothing (a hole) is missing (gate 0); samples already hidden at rest (a static
  design overlap: the right thigh pouch hangs over 1,283 of the right drum's 2,289) are reported as
  drum_rest_hidden_<s> and not counted.
"""

import json
import math
import os
import sys
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT = ARGS[0]
K_OVERRIDE = None
DUMP = None
CLOSE = '--close' in ARGS
TESTS = []
i = 1
while i < len(ARGS):
    if ARGS[i] == '--dump':
        DUMP = ARGS[i + 1]
        i += 2
        continue
    if ARGS[i] == '--k':
        K_OVERRIDE = json.loads(ARGS[i + 1])
        i += 2
        continue
    if ARGS[i] != '--close':
        TESTS.append(ARGS[i])
    i += 1

BOX = (np.array([-0.32, -0.22, -0.26]), np.array([0.32, 0.22, 0.24]))
GREY_MATS = {'Joint_Metal_v3', 'Joint_DarkMetal'}
CAP_PLANES = [((0.06, 0.0, -0.015), (0.481919, 0.0, -0.876216)), ((-0.06, 0.0, -0.015), (-0.481919, 0.0, -0.876216)),
              ((0.165645, -0.003944, 0.13747), (0.914674, -0.0018, 0.404188)),
              ((-0.164038, -0.048531, 0.127153), (-0.803962, -0.377282, 0.459678)),
              ((-0.167024, 0.019983, 0.15497), (-0.788854, 0.526769, 0.316581))]
W, H = 1280, 720
DRUM_R = 0.027  # drum face radius checked (stator face ~0.029-0.030 after the x0.86 shrink)
COUNT_Z = -0.20  # only triangles above this rest height count (the hip region); lower ones only occlude


def arm_objects():
    names = set()
    for cname in ('Arms_Left', 'Arms_Right'):
        col = bpy.data.collections.get(cname)
        if col:
            names |= {o.name for o in col.all_objects}
    return names


class Part:
    def __init__(self, obj):
        self.obj = obj
        self.skinned = any(m.type == 'ARMATURE' for m in obj.modifiers)
        me = obj.data
        me.calc_loop_triangles()
        n = len(me.vertices)
        co = np.empty(n * 3)
        me.vertices.foreach_get('co', co)
        self.co = co.reshape(-1, 3)
        tris = np.empty(len(me.loop_triangles) * 3, dtype=np.int64)
        me.loop_triangles.foreach_get('vertices', tris)
        tris = tris.reshape(-1, 3)
        mats = np.empty(len(me.loop_triangles), dtype=np.int64)
        me.loop_triangles.foreach_get('material_index', mats)
        wco = self.world_rest()
        cen = wco[tris].mean(axis=1)
        keep = np.all((cen > BOX[0]) & (cen < BOX[1]), axis=1)
        self.tris = tris[keep]
        names = [m.name if m else '' for m in me.materials]
        c = cen[keep]
        self.count = c[:, 2] > COUNT_Z
        self.grey = np.array([names[m] in GREY_MATS if m < len(names) else False for m in mats[keep]], dtype=bool) & self.count
        a, b, cc = wco[self.tris[:, 0]], wco[self.tris[:, 1]], wco[self.tris[:, 2]]
        nrm = np.cross(b - a, cc - a)
        nrm /= np.maximum(np.linalg.norm(nrm, axis=1), 1e-15)[:, None]
        cap = np.zeros(len(self.tris), bool)
        for p0, n0 in CAP_PLANES:
            p0, n0 = np.array(p0), np.array(n0) / np.linalg.norm(n0)
            cap |= (np.abs((c - p0) @ n0) < 3e-5) & (np.abs(nrm @ n0) > 0.999)
        self.cap = cap
        # two-sided triangles: a coincident twin with the opposite normal (double-sided walls / cups are built
        # that way); the BVH returns either twin, so a back hit on one of them is not a view into a hollow
        key = np.round(c / 1e-5).astype(np.int64)
        seen = {}
        twin = np.zeros(len(self.tris), bool)
        for t in range(len(key)):
            k = tuple(key[t])
            for u in seen.get(k, ()):
                if nrm[t] @ nrm[u] < -0.99:
                    twin[t] = twin[u] = True
            seen.setdefault(k, []).append(t)
        self.twin = twin
        self.rest_edges = None
        if self.skinned:
            e = np.vstack([self.tris[:, [0, 1]], self.tris[:, [1, 2]], self.tris[:, [2, 0]]])
            e = np.unique(np.sort(e, axis=1), axis=0)
            self.edges = e
            self.rest_len = np.linalg.norm(wco[e[:, 0]] - wco[e[:, 1]], axis=1)
            # band edges: vertices with more than one bone weight
            multi = np.zeros(n, bool)
            for v in me.vertices:
                ws = [g.weight for g in v.groups if g.weight > 1e-4]
                multi[v.index] = len(ws) > 1
            self.band = multi[e[:, 0]] | multi[e[:, 1]]

    def world_rest(self):
        mw = np.array(self.obj.matrix_world)
        return self.co @ mw[:3, :3].T + mw[:3, 3]

    def world_now(self, dg):
        if self.skinned:
            ev = self.obj.evaluated_get(dg)
            me = ev.to_mesh()
            n = len(me.vertices)
            co = np.empty(n * 3)
            me.vertices.foreach_get('co', co)
            ev.to_mesh_clear()
            co = co.reshape(-1, 3)
        else:
            co = self.co
        mw = np.array(self.obj.matrix_world)
        return co @ mw[:3, :3].T + mw[:3, 3]


def build_parts():
    arms = arm_objects()
    parts = []
    for o in bpy.context.scene.objects:
        if o.type != 'MESH' or o.hide_render or o.name in arms or o.name.startswith('_'):
            continue
        if not o.visible_get():
            continue
        p = Part(o)
        if len(p.tris):
            parts.append(p)
    return parts


def cameras():
    views = []
    for pitch in (-10, 10, 35):
        for yaw in range(0, 360, 45):
            views.append(('G', yaw, pitch, pc.GAME_TARGET, pc.GAME_DIST, 1))
    if CLOSE:
        for pitch in (-10, 10):
            for yaw in range(0, 360, 45):
                views.append(('C', yaw, pitch, pc.GAME_TARGET, pc.CLOSE_DIST, 2))
    return views


def view_basis(target, dist, yaw, pitch):
    eye = pc.view_eye(target, dist, yaw, pitch)
    fwd = (target - eye).normalized()
    right = fwd.cross(Vector((0, 0, 1))).normalized()
    up = right.cross(fwd)
    return np.array(eye), np.array(fwd), np.array(right), np.array(up)


def project_box(pts, eye, fwd, right, up):
    f = 1.0 / math.tan(math.radians(25))
    d = pts - eye
    z = d @ fwd
    x = (d @ right) / z * f * (H / 2) + W / 2
    y = -(d @ up) / z * f * (H / 2) + H / 2
    x0, y0 = max(0, int(x.min()) - 2), max(0, int(y.min()) - 2)
    x0, y0 = x0 - x0 % 2, y0 - y0 % 2  # round 4: one pixel lattice for every pose (CLOSE samples every 2nd pixel)
    return x0, min(W, int(x.max()) + 3), y0, min(H, int(y.max()) + 3)


def cast(bvh, eye, fwd, right, up, box, step):
    f = 1.0 / math.tan(math.radians(25))
    x0, x1, y0, y1 = box
    hits = []
    e = Vector(eye)
    for py in range(y0, y1, step):
        for px in range(x0, x1, step):
            dx = (px + 0.5 - W / 2) / (H / 2) / f
            dy = -(py + 0.5 - H / 2) / (H / 2) / f
            d = Vector(fwd + dx * right + dy * up).normalized()
            loc, nrm, idx, dist = bvh.ray_cast(e, d, 20.0)
            if idx is not None:
                hits.append((idx, float(nrm.dot(d)), loc))
    return hits


def evaluate(parts, dg, baseline=None):
    worlds = [p.world_now(dg) for p in parts]
    trees, offs = [], [0]
    for p, wv in zip(parts, worlds):
        trees.append(BVHTree.FromPolygons([tuple(v) for v in wv], p.tris.tolist(), all_triangles=True))
        offs.append(offs[-1] + len(p.tris))
    allv = np.vstack([wv for wv in worlds])
    vo = np.cumsum([0] + [len(wv) for wv in worlds])
    allt = np.vstack([p.tris + vo[i] for i, p in enumerate(parts)])
    big = BVHTree.FromPolygons([tuple(v) for v in allv], allt.tolist(), all_triangles=True)
    # bounding boxes for pair culling
    bbs = []
    for p, wv in zip(parts, worlds):
        pts = wv[p.tris.ravel()]
        bbs.append((pts.min(axis=0), pts.max(axis=0)))
    pairs = {}
    for a in range(len(parts)):
        for b in range(a + 1, len(parts)):
            if np.any(bbs[a][1] < bbs[b][0]) or np.any(bbs[b][1] < bbs[a][0]):
                continue
            ov = trees[a].overlap(trees[b])
            if ov:
                pairs[(a, b)] = set(ov)
    return worlds, big, offs, pairs, allv, allt


def stretch(parts, worlds):
    out = 0.0
    for p, wv in zip(parts, worlds):
        if not p.skinned:
            continue
        L = np.linalg.norm(wv[p.edges[:, 0]] - wv[p.edges[:, 1]], axis=1)
        r = np.abs(L / np.maximum(p.rest_len, 1e-9) - 1.0)[p.band]
        if len(r):
            out = max(out, float(r.max()))
    return out


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    if K_OVERRIDE:
        for pb in arm.pose.bones:
            base = pb.name.rsplit('.', 1)[0]
            if base in K_OVERRIDE:
                pb.bone['k_flex'], pb.bone['k_abd'], pb.bone['k_rot'] = K_OVERRIDE[base]
    bpy.context.view_layer.update()
    parts = build_parts()
    names = [p.obj.name for p in parts]
    print('VERIFY parts', len(parts), sum(len(p.tris) for p in parts), 'tris')
    views = cameras()
    allpts = np.vstack([p.world_rest()[p.tris.ravel()] for p in parts])
    lo, hi = allpts.min(axis=0), allpts.max(axis=0)
    corners = np.array([[x, y, z] for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2] - 0.45, hi[2])])
    dg = bpy.context.evaluated_depsgraph_get()
    # rest baseline
    worlds, big, offs, rest_pairs, _, _ = evaluate(parts, dg)
    # parts that move as one rigid body (same single bone) never cross anew: their pairs are skipped
    def rigid_bone(p):
        o = p.obj
        if o.parent_type == 'BONE':
            return o.parent_bone
        gs = [g.name for g in o.vertex_groups]
        return gs[0] if len(gs) == 1 else None
    rb = [rigid_bone(p) for p in parts]
    rest_set = {k: v for k, v in rest_pairs.items()}
    tri_owner = np.concatenate([np.full(len(p.tris), i) for i, p in enumerate(parts)])
    grey_all = np.concatenate([p.grey for p in parts])
    count_all = np.concatenate([p.count for p in parts])
    fill_all = np.concatenate([np.full(len(p.tris), p.obj.name.endswith(('_Fill', '_Liner'))) for p in parts])
    group = []
    for p in parts:
        n = p.obj.name
        g = 'side' if 'Plate_Side' in n else 'back' if 'Plate_Back' in n else 'motor' if 'Motor' in n or 'Window' in n             else 'other'
        group.append(g)
    cap_all = np.concatenate([p.cap for p in parts])
    twin_all = np.concatenate([p.twin for p in parts])
    print('VERIFY two-sided triangles', int(twin_all.sum()))
    rest_back, rest_cap = set(), set()
    for (kind, yaw, pitch, tgt, dist, step) in views:
        eye, fwd, right, up = view_basis(tgt, dist, yaw, pitch)
        box = project_box(corners, eye, fwd, right, up)
        for idx, nd, _loc in cast(big, eye, fwd, right, up, box, 1):  # round 4: every pixel (was `step`)
            if nd > 0:
                rest_back.add(idx)
            if cap_all[idx]:
                rest_cap.add(idx)
    rows = []
    dump_rows = []
    # drum: rotor-local centre and axis (rest flex axis) per side, sample grid
    drums = {}
    for s, side in (('L', 'Left'), ('R', 'Right')):
        ro = bpy.data.objects.get(f'{side}_Hip_Motor_Rotor')
        if ro is None or not ro.visible_get():
            continue
        ax, _ = pc.hip_axes_world(s, arm)
        a = ax['Hip_Flex']
        # round 4: the sample grid rides on the STATOR (the window's bone): in the rotor's frame the grid spun with the
        # hub (-flex), so the static right thigh pouch hid different samples at every flex angle (0-634 false misses)
        rotor = ro
        cen_w = sum((rotor.matrix_world @ Vector(c) for c in rotor.bound_box), Vector()) / 8.0
        st = bpy.data.objects.get(f'{side}_Hip_Motor_Stator')
        if st is not None and st.parent_bone != ro.parent_bone:
            ro = st
        mw = ro.matrix_world
        out = a if cen_w.x * a.x > 0 else -a
        own = {i for i, p in enumerate(parts) if p.obj.name in (f'{side}_Hip_Motor_Stator', f'{side}_Hip_Motor_Rotor')}
        o_loc = (mw.to_3x3().inverted() @ out).normalized()
        t1_loc = o_loc.orthogonal().normalized()  # round 4: tangents fixed in the stator frame (not re-picked per pose)
        drums[s] = (ro, mw.inverted() @ cen_w, o_loc, own, t1_loc, o_loc.cross(t1_loc))
    grid = [(u * 0.001, v * 0.001) for u in range(-27, 28) for v in range(-27, 28) if (u * u + v * v) * 1e-6 <= DRUM_R ** 2]
    drum_rest = {}  # per side: grid samples already hidden at rest (static design overlaps, e.g. the right thigh pouch)

    HIP_RESET = ('Hip_Flex.', 'Hip_Abd.', 'Hip_Rot.', 'Hip_Flex_H.', 'Hip_Abd_H.', 'Hip_Half.', 'Hip_Plate_', 'Hip_Motor.')

    def hip_rest_back():
        """Cycles: back-face triangles seen with the frame's pose but both hips (and their followers) at rest, so the
        see-through of a cycle frame counts only what the HIP motion opens (not the Root moving the whole body)."""
        snap = {pb.name: (pb.location.copy(), pb.rotation_quaternion.copy(), pb.rotation_euler.copy(), pb.scale.copy())
                for pb in arm.pose.bones}
        act = arm.animation_data.action if arm.animation_data else None
        arm.animation_data.action = None
        for pb in arm.pose.bones:
            l, q, e, sc = snap[pb.name]
            pb.location, pb.rotation_quaternion, pb.rotation_euler, pb.scale = l, q, e, sc
            if pb.name.startswith(HIP_RESET):
                pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
                pb.rotation_euler = (0.0, 0.0, 0.0)
        bpy.context.view_layer.update()
        dg3 = bpy.context.evaluated_depsgraph_get()
        w3, big3, _, _, _, _ = evaluate(parts, dg3)
        cnt = np.vstack([wv[p.tris[p.count].ravel()] for p, wv in zip(parts, w3) if p.count.any()])
        lo3, hi3 = cnt.min(axis=0) - 0.01, cnt.max(axis=0) + 0.01
        cn = np.array([[x, y, z] for x in (lo3[0], hi3[0]) for y in (lo3[1], hi3[1]) for z in (lo3[2], hi3[2])])
        base = set()
        for (kind, yaw, pitch, tgt, dist, step) in views:
            eye, fwd, right, up = view_basis(tgt, dist, yaw, pitch)
            for idx, nd, _loc in cast(big3, eye, fwd, right, up, project_box(cn, eye, fwd, right, up), 1):
                if nd > 0:
                    base.add(idx)
        arm.animation_data.action = act
        return base

    def measure(test, value, base_back=None):
        back_base = rest_back if base_back is None else base_back | rest_back
        bpy.context.view_layer.update()
        dg2 = bpy.context.evaluated_depsgraph_get()
        worlds, big, offs, pairs, allv, allt = evaluate(parts, dg2)
        bad = {}
        for (a, b), ov in pairs.items():
            if rb[a] is not None and rb[a] == rb[b]:
                continue
            new = ov - rest_set.get((a, b), set())
            for ta, tb in new:
                if parts[a].count[ta] or parts[b].count[tb]:
                    bad.setdefault(offs[a] + ta, [(a, b)]).append(offs[b] + tb)
                    bad.setdefault(offs[b] + tb, [(a, b)]).append(offs[a] + ta)

        def near_partner(idx, loc):
            # a pixel is a visible crossing only if its hit point lies within 3 mm of a triangle it crosses
            from mathutils.geometry import closest_point_on_tri
            for t in bad[idx][1:9]:
                v = allt[t]
                c = closest_point_on_tri(loc, Vector(allv[v[0]]), Vector(allv[v[1]]), Vector(allv[v[2]]))
                if (c - loc).length < 0.003:
                    return True
            return False
        res = {'test': test, 'value': value}
        pair_px = {}
        cnt = np.vstack([wv[p.tris[p.count].ravel()] for p, wv in zip(parts, worlds) if p.count.any()])
        lo2, hi2 = cnt.min(axis=0) - 0.01, cnt.max(axis=0) + 0.01
        corners_now = np.array([[x, y, z] for x in (lo2[0], hi2[0]) for y in (lo2[1], hi2[1]) for z in (lo2[2], hi2[2])])
        for kind in ('G', 'C'):
            res[f'{kind}_cross'] = res[f'{kind}_back'] = res[f'{kind}_grey'] = res[f'{kind}_cap'] = 0
            res[f'{kind}_px'] = 0
            res[f'{kind}_fill'] = 0
            for g in ('side', 'back', 'motor'):
                res[f'{kind}_cross_{g}'] = 0
        for (kind, yaw, pitch, tgt, dist, step) in views:
            eye, fwd, right, up = view_basis(tgt, dist, yaw, pitch)
            box = project_box(corners_now, eye, fwd, right, up)
            mult = step * step
            for idx, nd, loc in cast(big, eye, fwd, right, up, box, step):
                res[f'{kind}_px'] += mult
                if idx in bad and near_partner(idx, loc):
                    res[f'{kind}_cross'] += mult
                    k = bad[idx][0]
                    pair_px[k] = pair_px.get(k, 0) + mult
                    for g in {group[k[0]], group[k[1]]} - {'other'}:
                        res[f'{kind}_cross_{g}'] += mult
                if fill_all[idx] and count_all[idx]:
                    res[f'{kind}_fill'] += mult
                if nd > 0 and idx not in back_base and count_all[idx] and not twin_all[idx]:
                    res[f'{kind}_back'] += mult
                    if DUMP:
                        dump_rows.append((test, value, kind, yaw, pitch, names[tri_owner[idx]], *tuple(loc)))
                if grey_all[idx]:
                    res[f'{kind}_grey'] += mult
                if cap_all[idx] and idx not in rest_cap:
                    res[f'{kind}_cap'] += mult
        res['stretch'] = round(stretch(parts, worlds), 4)
        # deepest crossing (mm) over the new intersecting pairs, and flipped faces of skinned meshes
        best_d, best_pair = 0.0, ''
        pair_depth = {}
        trees_now = {}
        for (a, b), ov in pairs.items():
            if rb[a] is not None and rb[a] == rb[b]:
                continue
            new = ov - rest_set.get((a, b), set())
            new = [(ta, tb) for ta, tb in new if parts[a].count[ta] or parts[b].count[tb]]
            if not new:
                continue
            for x, y, sel in ((a, b, 0), (b, a, 1)):
                if y not in trees_now:
                    trees_now[y] = BVHTree.FromPolygons([tuple(v) for v in worlds[y]], parts[y].tris.tolist(),
                                                        all_triangles=True)
                vids = {int(v) for pr in new[:600] for v in parts[x].tris[pr[sel]]}
                for vi in vids:
                    p = Vector(worlds[x][vi])
                    loc, nrm, _, dist = trees_now[y].find_nearest(p, 0.02)
                    if loc is not None and (p - loc).dot(nrm) < 0:
                        if dist > best_d:
                            best_d, best_pair = dist, f'{names[x]}>{names[y]}'
                        if dist > pair_depth.get((a, b), 0.0):
                            pair_depth[(a, b)] = dist
        res['depth_mm'] = round(best_d * 1000, 2)
        res['depth_pair'] = best_pair
        # deepest crossing among the pairs that showed crossing pixels (what a camera sees)
        vis = [(pair_depth.get(k, 0.0), k) for k in pair_px]
        dv = max(vis, default=(0.0, None))
        res['depth_vis_mm'] = round(dv[0] * 1000, 2)
        res['depth_vis_pair'] = f'{names[dv[1][0]]}|{names[dv[1][1]]}' if dv[1] else ''
        nflip = 0
        for p, wv in zip(parts, worlds):
            if not p.skinned or not p.count.any():
                continue
            wr = p.world_rest()
            t = p.tris[p.count]
            n0 = np.cross(wr[t[:, 1]] - wr[t[:, 0]], wr[t[:, 2]] - wr[t[:, 0]])
            n1 = np.cross(wv[t[:, 1]] - wv[t[:, 0]], wv[t[:, 2]] - wv[t[:, 0]])
            ok = (np.linalg.norm(n0, axis=1) > 1e-10) & (np.linalg.norm(n1, axis=1) > 1e-10)
            nflip += int((((n0 * n1).sum(axis=1) < 0) & ok).sum())
        res['flips'] = nflip
        for s, (ro, c_loc, out_loc, own, t1_loc, t2_loc) in drums.items():
            mw = ro.matrix_world
            c = mw @ c_loc
            o = (mw.to_3x3() @ out_loc).normalized()
            t1 = (mw.to_3x3() @ t1_loc).normalized()
            t2 = (mw.to_3x3() @ t2_loc).normalized()
            miss = 0
            occ = {}
            hidden = set()
            for gi, (u, v) in enumerate(grid):
                q = c + t1 * u + t2 * v
                loc, nrm, idx, dist = big.ray_cast(q + o * 0.15, -o, 0.3)
                if idx is not None and tri_owner[idx] not in own and (loc - c).dot(o) < -0.001:
                    continue  # behind the rotor face: seen between the hub spokes (the window cup), not hidden
                if idx is None or tri_owner[idx] not in own:
                    hidden.add(gi)
                    if gi in drum_rest.get(s, ()):
                        continue
                    miss += 1
                    on = 'none' if idx is None else names[tri_owner[idx]]
                    occ[on] = occ.get(on, 0) + 1
            if test == '_rest_drum':
                drum_rest[s] = hidden
            res[f'drum_miss_{s}'] = miss
            res[f'drum_rest_hidden_{s}'] = len(drum_rest.get(s, hidden))
            if occ:
                res[f'drum_occ_{s}'] = ' '.join(f'{k}:{n}' for k, n in sorted(occ.items(), key=lambda kv: -kv[1])[:3])
        res['drum_n'] = len(grid)
        top = sorted(pair_px.items(), key=lambda kv: -kv[1])[:4]
        res['pairs'] = ' '.join(f'{names[a]}|{names[b]}:{n}' for (a, b), n in top)
        rows.append(res)
        print('ROW', json.dumps(res), flush=True)

    t0 = time.time()
    if drums:  # rest baseline of the drum samples (not a row)
        pc.clear_pose(arm)
        pc.apply_followers(arm)
        measure('_rest_drum', 0)
        rows.pop()
    for test in TESTS:
        if test == 'P_rest':
            pc.clear_pose(arm)
            pc.apply_followers(arm)
            measure('P_rest', 0)
            continue
        if test.startswith('S_'):
            spec = test[2:].split(':')
            bone = spec[0]
            key, side = bone.split('.')
            rng = {'Hip_Flex': (-25, 110, 2), 'Hip_Abd': (-15, 35, 2), 'Hip_Rot': (-30, 30, 2)}[key]
            if len(spec) == 4:
                rng = (float(spec[1]), float(spec[2]), float(spec[3]))
            v = rng[0]
            while v <= rng[1] + 1e-6:
                pc.clear_pose(arm)
                pc.set_anat(bone, v, arm)
                pc.apply_followers(arm)
                measure(test, v)
                v += rng[2]
            continue
        if test.startswith('M_'):
            side, _, vals = test[2:].partition(':')
            f, a, r = (float(x) for x in vals.replace('/', ',').split(','))
            pc.clear_pose(arm)
            for s in ('L', 'R') if side == 'B' else (side,):
                pc.set_hip(s, f, a, r, arm)
            pc.apply_followers(arm)
            measure(test, 0)
            continue
        if test.startswith('Y_'):
            spec = test[2:].split(':')
            name = spec[0]
            stride = int(spec[1]) if len(spec) > 1 and spec[1] else 1
            half = len(spec) > 2 and spec[2] == '1'
            action = bpy.data.actions[name]
            pc.clear_pose(arm)
            arm.animation_data_create()
            arm.animation_data.action = action
            s0, s1 = int(action.frame_range[0]), int(action.frame_range[1])
            for f in range(s0, s1 + 1, stride):
                for fr, sub in ((f, 0.0), (f, 0.5)) if half and f < s1 else ((f, 0.0),):
                    bpy.context.scene.frame_set(fr, subframe=sub)
                    base = hip_rest_back()
                    bpy.context.scene.frame_set(fr, subframe=sub)
                    measure(test, fr + sub, base)
            arm.animation_data.action = None
    keys = ['test', 'value', 'G_px', 'G_cross', 'G_cross_side', 'G_cross_back', 'G_cross_motor', 'G_back', 'G_fill',
            'G_grey', 'G_cap', 'C_px', 'C_cross', 'C_cross_side', 'C_cross_back', 'C_cross_motor', 'C_back', 'C_fill',
            'C_grey', 'C_cap', 'stretch', 'drum_miss_L', 'drum_miss_R', 'drum_rest_hidden_L', 'drum_rest_hidden_R',
            'drum_n', 'depth_mm', 'depth_pair', 'depth_vis_mm', 'depth_vis_pair', 'flips', 'pairs']
    with open(OUT, 'w') as f:
        f.write(','.join(keys) + '\n')
        for r in rows:
            f.write(','.join(str(r.get(k, '')) for k in keys) + '\n')
    if DUMP:
        with open(DUMP, 'w') as f:
            f.write('test,value,kind,yaw,pitch,object,x,y,z' + chr(10))
            for r in dump_rows:
                f.write(','.join(str(x) for x in r) + chr(10))
    print('VERIFY DONE', len(rows), 'rows', round(time.time() - t0, 1), 's')


main()
