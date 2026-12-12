"""Survey of the pelvis region of Body_Torso (headless; read-only on the blend):

    blender -b Sentinel_Rig.blend --python pelvis_survey.py -- OUT_DIR

Computes a per-vertex groove score (concavity) on Body_Torso below z = 0.26 m, writes it as a colour attribute on
a temporary copy, and renders ORTHOGRAPHIC views (front, back, left, right, below; known world <-> pixel mapping,
see ortho_map.json) of the torso alone: textured (EEVEE), groove map (Workbench, attribute colours) and material /
boundary map. Also dumps groove scores (npz) for the cut-path search.
"""

import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

OUT = sys.argv[sys.argv.index('--') + 1]
os.makedirs(OUT, exist_ok=True)
ZMAX = 0.26
ORTHO_W = 0.60
RES = (1280, 720)
CENTER_Z = 0.075
VIEWS = {  # name: (eye direction from target, up), ortho; pixel u -> world axis
    'front': (Vector((0, -1, 0)), Vector((0, 0, 1))),
    'back': (Vector((0, 1, 0)), Vector((0, 0, 1))),
    'left': (Vector((1, 0, 0)), Vector((0, 0, 1))),
    'right': (Vector((-1, 0, 0)), Vector((0, 0, 1))),
    'below': (Vector((0, 0, -1)), Vector((0, -1, 0))),
}


def groove_scores(obj):
    me = obj.data
    n = len(me.vertices)
    co = np.empty(n * 3)
    me.vertices.foreach_get('co', co)
    co = co.reshape(-1, 3)
    nor = np.empty(n * 3)
    me.vertices.foreach_get('normal', nor)
    nor = nor.reshape(-1, 3)
    ev = np.empty(len(me.edges) * 2, dtype=np.int64)
    me.edges.foreach_get('vertices', ev)
    ev = ev.reshape(-1, 2)
    # umbrella vector projected on the normal, normalised by mean edge length -> + = concave (groove bottom)
    acc = np.zeros((n, 3))
    cnt = np.zeros(n)
    np.add.at(acc, ev[:, 0], co[ev[:, 1]])
    np.add.at(acc, ev[:, 1], co[ev[:, 0]])
    np.add.at(cnt, ev[:, 0], 1)
    np.add.at(cnt, ev[:, 1], 1)
    cnt = np.maximum(cnt, 1)
    lap = acc / cnt[:, None] - co
    elen = np.linalg.norm(co[ev[:, 0]] - co[ev[:, 1]], axis=1)
    mlen = np.zeros(n)
    np.add.at(mlen, ev[:, 0], elen)
    np.add.at(mlen, ev[:, 1], elen)
    mlen = mlen / cnt
    raw = np.einsum('ij,ij->i', lap, nor) / np.maximum(mlen, 1e-6)
    # multi-scale: smooth twice over the 1-ring, keeps narrow grooves
    s = raw.copy()
    for _ in range(2):
        acc1 = np.zeros(n)
        np.add.at(acc1, ev[:, 0], s[ev[:, 1]])
        np.add.at(acc1, ev[:, 1], s[ev[:, 0]])
        s = 0.5 * s + 0.5 * acc1 / cnt
    return co, nor, ev, s, mlen


def main():
    scene = bpy.context.scene
    pc.clear_pose()
    torso = bpy.data.objects['Body_Torso']
    co, nor, ev, score, mlen = groove_scores(torso)
    mw = np.array(torso.matrix_world)
    wco = co @ mw[:3, :3].T + mw[:3, 3]
    region = wco[:, 2] < ZMAX
    np.savez_compressed(os.path.join(OUT, 'torso_groove.npz'), score=score, co=wco, region=region, mlen=mlen)
    print('GROOVE stats region', np.percentile(score[region], [1, 5, 50, 95, 99]).round(3), 'mean edge mm',
          round(float(np.median(mlen[region])) * 1000, 3))

    # boundary loops (open edges) of the torso + material 1 faces
    bm = bmesh.new()
    bm.from_mesh(torso.data)
    bnd = [e for e in bm.edges if e.is_boundary]
    mat_count = {}
    for f in bm.faces:
        mat_count[f.material_index] = mat_count.get(f.material_index, 0) + 1
    print('BOUNDARY edges', len(bnd), 'faces per material', mat_count, [m.name for m in torso.data.materials])
    bm.free()

    # temp copy with colour attribute
    vis_copy = torso.copy()
    vis_copy.data = torso.data.copy()
    scene.collection.objects.link(vis_copy)
    me = vis_copy.data
    attr = me.color_attributes.new('_groove', 'FLOAT_COLOR', 'POINT')
    t = np.clip(score / 0.6, -1, 1)
    col = np.zeros((len(t), 4))
    col[:, 0] = np.clip(t, 0, 1)            # groove = red
    col[:, 2] = np.clip(-t, 0, 1) * 0.6     # ridge = blue
    col[:, 1] = 0.25 * (1 - np.abs(t))
    col[:, 3] = 1
    attr.data.foreach_set('color', col.ravel())
    me.color_attributes.active_color = attr
    # matid copy colour
    attr2 = me.color_attributes.new('_mat', 'FLOAT_COLOR', 'CORNER')
    mats = np.empty(len(me.polygons), dtype=np.int64)
    me.polygons.foreach_get('material_index', mats)
    loop_tot = np.empty(len(me.polygons), dtype=np.int64)
    me.polygons.foreach_get('loop_total', loop_tot)
    lc = np.repeat(mats, loop_tot)
    c2 = np.where(lc[:, None] == 1, [[1.0, 0.8, 0.0, 1.0]], [[0.35, 0.35, 0.38, 1.0]])
    attr2.data.foreach_set('color', c2.ravel())

    keep = {vis_copy.name}
    for o in scene.objects:
        if o.type == 'MESH':
            o.hide_render = o.name not in keep and o.name != 'Body_Torso'
    cam = pc.ensure_camera('_sv_cam')
    cam.data.type = 'ORTHO'
    cam.data.ortho_scale = ORTHO_W
    cam.data.sensor_fit = 'HORIZONTAL'
    target = Vector((0, 0, CENTER_Z))
    mapping = {}
    for mode in ('tex', 'groove', 'mat'):
        vis_copy.hide_render = mode == 'tex'
        torso.hide_render = mode != 'tex'
        if mode == 'tex':
            pc.setup_render('EEVEE', RES)
        else:
            pc.setup_render('WORKBENCH', RES)
            sh = scene.display.shading
            sh.color_type = 'VERTEX'
            me.color_attributes.active_color = me.color_attributes['_groove' if mode == 'groove' else '_mat']
            sh.light = 'FLAT' if mode == 'groove' else 'STUDIO'
        for name, (d, up) in VIEWS.items():
            tgt = Vector((0, 0, -0.05)) if name == 'below' else target
            eye = tgt + d * 2.0
            cam.location = eye
            cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler() if name != 'below' else (
                (-d).to_track_quat('-Z', 'Y').to_euler())
            if name == 'below':
                cam.rotation_euler = (0.0, math.pi, 0.0)  # looking up +Z, image up = +Y... fixed below
                cam.rotation_euler = (math.pi, 0.0, 0.0)
            bpy.context.view_layer.update()
            mwc = cam.matrix_world
            right = (mwc.to_3x3() @ Vector((1, 0, 0))).normalized()
            upv = (mwc.to_3x3() @ Vector((0, 1, 0))).normalized()
            mapping[name] = {'center': list(tgt), 'right': list(right), 'up': list(upv),
                             'm_per_px': ORTHO_W / RES[0], 'res': RES, 'view_dir': list(-d)}
            pc.render_to(os.path.join(OUT, f'{mode}_{name}.png'))
    json.dump(mapping, open(os.path.join(OUT, 'ortho_map.json'), 'w'), indent=1)
    print('SURVEY DONE')


main()
