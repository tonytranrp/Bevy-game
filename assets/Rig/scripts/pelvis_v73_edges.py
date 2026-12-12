"""Border raggedness and open / non-manifold edges of pelvis objects (Blender 5.3; headless or live via runpy):

    blender -b BLEND --python pelvis_v73_edges.py -- OUT.csv [OBJECT ...]

Per object: open (boundary) edges, non-manifold edges (> 2 faces), boundary loops; raggedness of the boundary =
turning angle between consecutive boundary edges of each loop, measured in the local surface tangent plane
(projected on the plane normal to the averaged vertex normal), counted as turns > 35 deg per 10 cm of border
(brief X3); also the mean |turn| in degrees. Default objects: every pelvis piece and fill (rest pose, world space).
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

DEFAULT_KEYS = ('Pelvis_', '_Hip_Plate_', '_01_Hip', '_Hip_Ball', '_Hip_Motor_', '_Window_Fill', '_Hip_Housing')


def loops_of(bm):
    """Boundary loops (lists of BMVerts in order)."""
    bverts = {v for v in bm.verts if any(e.is_boundary for e in v.link_edges)}
    seen = set()
    loops = []
    for v0 in bverts:
        if v0 in seen:
            continue
        loop = [v0]
        seen.add(v0)
        prev, cur = None, v0
        while True:
            nxt = None
            for e in cur.link_edges:
                if e.is_boundary:
                    o = e.other_vert(cur)
                    if o is not prev and o not in seen:
                        nxt = o
                        break
            if nxt is None:
                break
            loop.append(nxt)
            seen.add(nxt)
            prev, cur = cur, nxt
        if len(loop) >= 3:
            loops.append(loop)
    return loops


def measure(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    mw = ob.matrix_world
    nm = mw.to_3x3().inverted().transposed()
    open_e = sum(1 for e in bm.edges if e.is_boundary)
    nonman = sum(1 for e in bm.edges if len(e.link_faces) > 2)
    loops = loops_of(bm)
    sharp, length, turns = 0, 0.0, []
    for loop in loops:
        pts = [mw @ v.co for v in loop]
        nrm = [(nm @ v.normal).normalized() for v in loop]
        n = len(pts)
        for i in range(n):
            a, b, c = pts[i - 1], pts[i], pts[(i + 1) % n]
            t = nrm[i]
            d1 = (b - a) - t * (b - a).dot(t)
            d2 = (c - b) - t * (c - b).dot(t)
            length += (c - b).length
            if d1.length < 1e-7 or d2.length < 1e-7:
                continue
            ang = math.degrees(d1.angle(d2))
            turns.append(ang)
            if ang > 35.0:
                sharp += 1
    bm.free()
    per10 = sharp / max(length / 0.1, 1e-9)
    mean = sum(turns) / len(turns) if turns else 0.0
    return {'open_edges': open_e, 'nonmanifold_edges': nonman, 'loops': len(loops), 'border_m': round(length, 4),
            'turns_gt35': sharp, 'turns_gt35_per_10cm': round(per10, 2), 'mean_turn_deg': round(mean, 2)}


def run(out, names):
    if not names:
        names = [o.name for o in bpy.context.scene.objects if o.type == 'MESH' and o.visible_get() and not o.hide_render
                 and any(k in o.name for k in DEFAULT_KEYS)]
    rows = []
    for n in sorted(names):
        ob = bpy.data.objects.get(n)
        if ob is None:
            continue
        r = measure(ob)
        rows.append((n, r))
        print('EDGES', n, r, flush=True)
    keys = ['open_edges', 'nonmanifold_edges', 'loops', 'border_m', 'turns_gt35', 'turns_gt35_per_10cm', 'mean_turn_deg']
    with open(out, 'w') as f:
        f.write('object,' + ','.join(keys) + '\n')
        for n, r in rows:
            f.write(n + ',' + ','.join(str(r[k]) for k in keys) + '\n')
    return rows


if __name__ == '__main__' and '--' in sys.argv:
    a = sys.argv[sys.argv.index('--') + 1:]
    run(a[0], a[1:])
