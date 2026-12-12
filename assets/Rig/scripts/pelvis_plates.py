"""Plate map of the pelvis region of Body_Torso: watershed of the groove score (headless, read-only on the blend):

    blender -b Sentinel_Rig.blend --python pelvis_plates.py -- OUT_DIR [T_MARK] [MIN_SIZE]

The torso mesh is split at UV seams (glTF import), so topology is rebuilt on WELDED positions (exact matches).
Groove score s = umbrella (Laplacian) vector . vertex normal / mean edge length, smoothed twice (+ = concave).
Markers = connected components of s < T_MARK with >= MIN_SIZE vertices; then a priority flood grows every marker
into higher s, so two plates meet on the groove BOTTOM (ridge of s). Writes plates.npz (per original vertex: welded
id, label, s; per face: label = label of the most vertices), and ortho renders of the label map with label numbers.
Cap faces (planar leg / pouch caps from the part split, on the manifest cut planes) get label -2.
"""

import heapq
import json
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
OUT = ARGS[0]
T_MARK = float(ARGS[1]) if len(ARGS) > 1 else 0.02
MIN_SIZE = int(ARGS[2]) if len(ARGS) > 2 else 150
ZMAX = 0.25
os.makedirs(OUT, exist_ok=True)

# Planar caps of the part split (Legs manifest cut planes; belt pouch planes), world = blend space.
CAP_PLANES = {
    'leg_L': ((0.06, 0.0, -0.015), (0.481919, 0.0, -0.876216)),
    'leg_R': ((-0.06, 0.0, -0.015), (-0.481919, 0.0, -0.876216)),
    'pouch_L': ((0.165645, -0.003944, 0.13747), (0.914674, -0.0018, 0.404188)),
    'pouch_R_front': ((-0.164038, -0.048531, 0.127153), (-0.803962, -0.377282, 0.459678)),
    'pouch_R_back': ((-0.167024, 0.019983, 0.15497), (-0.788854, 0.526769, 0.316581)),
}


def mesh_arrays(obj):
    me = obj.data
    n = len(me.vertices)
    co = np.empty(n * 3)
    me.vertices.foreach_get('co', co)
    co = co.reshape(-1, 3)
    mw = np.array(obj.matrix_world)
    co = co @ mw[:3, :3].T + mw[:3, 3]
    me.calc_loop_triangles()
    tris = np.empty(len(me.loop_triangles) * 3, dtype=np.int64)
    me.loop_triangles.foreach_get('vertices', tris)
    tris = tris.reshape(-1, 3)
    tri_poly = np.empty(len(me.loop_triangles), dtype=np.int64)
    me.loop_triangles.foreach_get('polygon_index', tri_poly)
    loop_tot = np.empty(len(me.polygons), dtype=np.int64)
    me.polygons.foreach_get('loop_total', loop_tot)
    loops = np.empty(len(me.loops), dtype=np.int64)
    me.loops.foreach_get('vertex_index', loops)
    return co, tris, tri_poly, loop_tot, loops


def weld(co):
    key = np.round(co * 1e6).astype(np.int64)
    _, wid, inv_counts = np.unique(key, axis=0, return_inverse=True, return_counts=True)
    wid = wid.ravel()
    nw = wid.max() + 1
    wco = np.zeros((nw, 3))
    wco[wid] = co
    return wid, wco


def main():
    pc.clear_pose()
    torso = bpy.data.objects['Body_Torso']
    co, tris, tri_poly, loop_tot, loops = mesh_arrays(torso)
    wid, wco = weld(co)
    npoly = len(loop_tot)
    starts = np.concatenate([[0], np.cumsum(loop_tot)[:-1]])
    # polygon -> welded vertex lists (faces are tris/quads)
    poly_w = [wid[loops[s:s + t]] for s, t in zip(starts, loop_tot)]
    # face normals / centroids
    pc_ = np.array([wco[p].mean(axis=0) for p in poly_w])
    pn = []
    for p in poly_w:
        a, b, c = wco[p[0]], wco[p[1]], wco[p[2]]
        nrm = np.cross(b - a, c - a)
        ln = np.linalg.norm(nrm)
        pn.append(nrm / ln if ln > 0 else nrm)
    pn = np.array(pn)
    # caps
    cap = np.full(npoly, '', dtype=object)
    for name, (p0, n0) in CAP_PLANES.items():
        p0, n0 = np.array(p0), np.array(n0) / np.linalg.norm(n0)
        d = np.abs((pc_ - p0) @ n0)
        par = np.abs(pn @ n0)
        sel = (d < 2e-5) & (par > 0.999)
        cap[sel] = name
    # welded edges
    e = []
    for p in poly_w:
        k = len(p)
        for i in range(k):
            a, b = p[i], p[(i + 1) % k]
            if a != b:
                e.append((min(a, b), max(a, b)))
    e = np.unique(np.array(e, dtype=np.int64), axis=0)
    nw = len(wco)
    # vertex normals (area-weighted, non-cap faces only)
    vn = np.zeros((nw, 3))
    for fi, p in enumerate(poly_w):
        if cap[fi] == '':
            vn[p] += pn[fi]
    vn /= np.maximum(np.linalg.norm(vn, axis=1), 1e-12)[:, None]
    cnt = np.zeros(nw)
    acc = np.zeros((nw, 3))
    np.add.at(acc, e[:, 0], wco[e[:, 1]])
    np.add.at(acc, e[:, 1], wco[e[:, 0]])
    np.add.at(cnt, e[:, 0], 1)
    np.add.at(cnt, e[:, 1], 1)
    cnt = np.maximum(cnt, 1)
    elen = np.linalg.norm(wco[e[:, 0]] - wco[e[:, 1]], axis=1)
    mlen = np.zeros(nw)
    np.add.at(mlen, e[:, 0], elen)
    np.add.at(mlen, e[:, 1], elen)
    mlen /= cnt
    s = np.einsum('ij,ij->i', acc / cnt[:, None] - wco, vn) / np.maximum(mlen, 1e-9)
    for _ in range(2):
        a1 = np.zeros(nw)
        np.add.at(a1, e[:, 0], s[e[:, 1]])
        np.add.at(a1, e[:, 1], s[e[:, 0]])
        s = 0.5 * s + 0.5 * a1 / cnt
    # cap vertices: exclude from the flood (they get their own label)
    capv = np.zeros(nw, bool)
    for fi, p in enumerate(poly_w):
        if cap[fi] != '':
            capv[p] = True
    surfv = np.zeros(nw, bool)
    for fi, p in enumerate(poly_w):
        if cap[fi] == '':
            surfv[p] = True
    rim = capv & surfv
    region = (wco[:, 2] < ZMAX) & surfv
    # adjacency (CSR)
    order = np.argsort(np.concatenate([e[:, 0], e[:, 1]]))
    src = np.concatenate([e[:, 0], e[:, 1]])[order]
    dst = np.concatenate([e[:, 1], e[:, 0]])[order]
    ptr = np.searchsorted(src, np.arange(nw + 1))
    # markers
    low = region & (s < T_MARK)
    label = np.full(nw, -1, dtype=np.int64)
    nlab = 0
    sizes = []
    for v in np.nonzero(low)[0]:
        if label[v] != -1:
            continue
        stack = [v]
        label[v] = nlab
        comp = [v]
        while stack:
            x = stack.pop()
            for y in dst[ptr[x]:ptr[x + 1]]:
                if low[y] and label[y] == -1:
                    label[y] = nlab
                    stack.append(y)
                    comp.append(y)
        if len(comp) < MIN_SIZE:
            label[np.array(comp)] = -1
        else:
            sizes.append(len(comp))
            nlab += 1
    # relabel to consecutive
    used = np.unique(label[label >= 0])
    remap = np.full(label.max() + 2, -1)
    remap[used] = np.arange(len(used))
    label = np.where(label >= 0, remap[np.maximum(label, 0)], -1)
    # priority flood (grow into higher s)
    heap = []
    for v in np.nonzero(label >= 0)[0]:
        for y in dst[ptr[v]:ptr[v + 1]]:
            if region[y] and label[y] == -1:
                heapq.heappush(heap, (s[y], int(y), int(label[v])))
    while heap:
        sv, y, lab = heapq.heappop(heap)
        if label[y] != -1:
            continue
        label[y] = lab
        for z in dst[ptr[y]:ptr[y + 1]]:
            if region[z] and label[z] == -1:
                heapq.heappush(heap, (s[z], int(z), lab))
    # face labels
    flab = np.full(npoly, -1, dtype=np.int64)
    for fi, p in enumerate(poly_w):
        if cap[fi] != '':
            flab[fi] = -2
            continue
        ls = label[p]
        ls = ls[ls >= 0]
        if len(ls):
            vals, c = np.unique(ls, return_counts=True)
            flab[fi] = vals[np.argmax(c)]
    nl = int(label.max() + 1)
    cent = np.zeros((nl, 3))
    nmean = np.zeros((nl, 3))
    area_n = np.zeros(nl)
    ok = flab >= 0
    np.add.at(cent, flab[ok], pc_[ok])
    np.add.at(nmean, flab[ok], pn[ok])
    np.add.at(area_n, flab[ok], 1)
    cent /= np.maximum(area_n, 1)[:, None]
    nmean /= np.maximum(np.linalg.norm(nmean, axis=1), 1e-12)[:, None]
    np.savez_compressed(os.path.join(OUT, 'plates.npz'), wid=wid, wco=wco, s=s, label=label, flab=flab,
                        cap=np.array([c or '' for c in cap], dtype='U16'), cent=cent, nmean=nmean, nfaces=area_n, rim=rim,
                        edges=e, fcent=pc_, fnorm=pn,
                        loops_w=wid[loops], loop_tot=loop_tot)
    print('PLATES', nl, 'labels; caps', {k: int((cap == k).sum()) for k in CAP_PLANES}, 'unlabelled region faces',
          int(((flab == -1) & (pc_[:, 2] < ZMAX)).sum()))

    # colour attribute on a temp copy (corner domain) for renders
    vis = torso.copy()
    vis.data = torso.data.copy()
    bpy.context.scene.collection.objects.link(vis)
    me = vis.data
    rng = np.random.default_rng(7)
    pal = rng.uniform(0.15, 0.95, size=(max(nl, 1), 3))
    fcol = np.where(flab[:, None] >= 0, pal[np.maximum(flab, 0)], 0.05)
    fcol[flab == -2] = (1.0, 1.0, 1.0)
    attr = me.color_attributes.new('_plates', 'FLOAT_COLOR', 'CORNER')
    lc = np.repeat(fcol, loop_tot, axis=0)
    attr.data.foreach_set('color', np.hstack([lc, np.ones((len(lc), 1))]).ravel())
    me.color_attributes.active_color = attr
    for o in bpy.context.scene.objects:
        if o.type == 'MESH':
            o.hide_render = o is not vis
    pc.setup_render('WORKBENCH', (1280, 720))
    sh = bpy.context.scene.display.shading
    sh.color_type = 'VERTEX'
    sh.light = 'STUDIO'
    sh.show_cavity = True
    cam = pc.ensure_camera('_pl_cam')
    cam.data.type = 'ORTHO'
    cam.data.sensor_fit = 'HORIZONTAL'
    cam.data.ortho_scale = 0.6
    views = {'front': (Vector((0, -1, 0)), (0, 0, 0.075)), 'back': (Vector((0, 1, 0)), (0, 0, 0.075)),
             'left': (Vector((1, 0, 0)), (0, 0, 0.075)), 'right': (Vector((-1, 0, 0)), (0, 0, 0.075)),
             'below': (Vector((0, 0, -1)), (0, 0, -0.05)), 'front_left': (Vector((0.707, -0.707, 0)), (0, 0, 0.075)),
             'back_left': (Vector((0.707, 0.707, 0)), (0, 0, 0.075)),
             'front_right': (Vector((-0.707, -0.707, 0)), (0, 0, 0.075)),
             'back_right': (Vector((-0.707, 0.707, 0)), (0, 0, 0.075))}
    proj = {}
    for name, (d, tgt) in views.items():
        tgt = Vector(tgt)
        cam.location = tgt + d * 2.0
        if name == 'below':
            cam.rotation_euler = (3.14159265, 0.0, 0.0)
        else:
            cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
        bpy.context.view_layer.update()
        r3 = cam.matrix_world.to_3x3()
        right, up, fwd = r3 @ Vector((1, 0, 0)), r3 @ Vector((0, 1, 0)), r3 @ Vector((0, 0, -1))
        proj[name] = {'center': list(tgt), 'right': list(right), 'up': list(up), 'fwd': list(fwd),
                      'm_per_px': 0.6 / 1280}
        pc.render_to(os.path.join(OUT, f'plates_{name}.png'))
    json.dump(proj, open(os.path.join(OUT, 'proj.json'), 'w'), indent=1)
    print('PLATES DONE')


main()
