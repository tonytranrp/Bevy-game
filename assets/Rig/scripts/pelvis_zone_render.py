"""Renders Body_Torso with faces coloured by zone (ortho views; plan pictures), optionally with red cut lines:

    blender -b Sentinel_Rig.blend --python pelvis_zone_render.py -- ZONES.npz OUT_DIR [lines]

`lines`: the zone borders (edges between faces of different zones, caps excluded) are drawn as bright red tubes,
like the user's red lines, on the TEXTURED torso.
"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:]
ZNPZ, OUT = ARGS[0], ARGS[1]
LINES = 'lines' in ARGS[2:]
os.makedirs(OUT, exist_ok=True)
COLS = [(0.35, 0.35, 0.37), (0.85, 0.65, 0.1), (0.9, 0.9, 0.9), (0.15, 0.45, 0.95), (0.2, 0.8, 0.35),
        (0.75, 0.2, 0.85), (0.95, 0.35, 0.2), (0.1, 0.1, 0.1), (0.1, 0.1, 0.1), (1.0, 0.0, 0.5)]
VIEWS = {'front': (Vector((0, -1, 0)), 0.075), 'back': (Vector((0, 1, 0)), 0.075), 'left': (Vector((1, 0, 0)), 0.075),
         'right': (Vector((-1, 0, 0)), 0.075), 'below': (Vector((0, 0, -1)), -0.05),
         'front_left': (Vector((0.707, -0.707, 0)), 0.075), 'back_right': (Vector((-0.707, 0.707, 0)), 0.075)}


def border_curve(torso, zone):
    """Curve object along edges between faces of different (non-cap) zones; welded by position."""
    me = torso.data
    mw = torso.matrix_world
    edge_faces = {}
    for p in me.polygons:
        vs = [tuple(np.round(np.array(me.vertices[v].co) * 1e6).astype(np.int64)) for v in p.vertices]
        for i in range(len(vs)):
            a, b = vs[i], vs[(i + 1) % len(vs)]
            key = (a, b) if a < b else (b, a)
            edge_faces.setdefault(key, []).append(p.index)
    cd = bpy.data.curves.new('_cutlines', 'CURVE')
    cd.dimensions = '3D'
    cd.bevel_depth = 0.0012
    n = 0
    for (a, b), fs in edge_faces.items():
        zs = {int(zone[f]) for f in fs}
        zs -= {7, 8, 9}
        if len(zs) >= 2 and not zs <= {0, 1, 2}:
            sp = cd.splines.new('POLY')
            sp.points.add(1)
            for i, k in enumerate((a, b)):
                co = mw @ Vector(np.array(k) / 1e6)
                sp.points[i].co = (co.x, co.y, co.z, 1.0)
            n += 1
    ob = bpy.data.objects.new('_cutlines', cd)
    bpy.context.scene.collection.objects.link(ob)
    mat = bpy.data.materials.new('_red')
    mat.use_nodes = True
    bsdf = next(nd for nd in mat.node_tree.nodes if nd.type == 'BSDF_PRINCIPLED')
    bsdf.inputs['Base Color'].default_value = (1, 0, 0, 1)
    bsdf.inputs['Emission Color'].default_value = (1, 0, 0, 1)
    bsdf.inputs['Emission Strength'].default_value = 3.0
    cd.materials.append(mat)
    return ob, n


def main():
    pc.clear_pose()
    zone = np.load(ZNPZ)['zone']
    torso = bpy.data.objects['Body_Torso']
    vis = torso.copy()
    vis.data = torso.data.copy()
    bpy.context.scene.collection.objects.link(vis)
    me = vis.data
    loop_tot = np.empty(len(me.polygons), dtype=np.int64)
    me.polygons.foreach_get('loop_total', loop_tot)
    fcol = np.array([COLS[z] for z in zone])
    attr = me.color_attributes.new('_zones', 'FLOAT_COLOR', 'CORNER')
    lc = np.repeat(fcol, loop_tot, axis=0)
    attr.data.foreach_set('color', np.hstack([lc, np.ones((len(lc), 1))]).ravel())
    me.color_attributes.active_color = attr
    lines = None
    if LINES:
        lines, n = border_curve(torso, zone)
        print('BORDER edges', n)
    for o in bpy.context.scene.objects:
        if o.type in ('MESH', 'CURVE'):
            o.hide_render = True
    cam = pc.ensure_camera('_zr_cam')
    cam.data.type = 'ORTHO'
    cam.data.sensor_fit = 'HORIZONTAL'
    cam.data.ortho_scale = 0.6
    for mode in (('tex',) if LINES else ('zones',)):
        if mode == 'zones':
            vis.hide_render = False
            pc.setup_render('WORKBENCH', (1280, 720))
            sh = bpy.context.scene.display.shading
            sh.color_type = 'VERTEX'
            sh.light = 'STUDIO'
            sh.show_cavity = True
        else:
            torso.hide_render = False
            lines.hide_render = False
            pc.setup_render('EEVEE', (1280, 720))
        for name, (d, cz) in VIEWS.items():
            tgt = Vector((0, 0, cz))
            cam.location = tgt + d * 2.0
            cam.rotation_euler = (math.pi, 0, 0) if name == 'below' else (-d).to_track_quat('-Z', 'Y').to_euler()
            pc.render_to(os.path.join(OUT, f'{"cuts" if LINES else "zones"}_{name}.png'))
    print('ZONE RENDER DONE')


main()
