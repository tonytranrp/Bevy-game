"""Groove-bottom share of the zone borders (system Python + numpy + scipy):

    python -B pelvis_cut_stats.py PLATES_DIR ZONES.npz OUT.json

Border vertices = end vertices of mesh edges between faces of two different zones (caps excluded, at least one of
them moving). A border vertex lies on the groove bottom when its groove score s > 0.005 and s >= 0.7 x the largest s
of the vertices within 3 mm. Also: distance of each border vertex to the nearest groove-bottom vertex ("offset").
"""

import json
import sys
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

pl = np.load(sys.argv[1] + '/plates.npz')
zone = np.load(sys.argv[2])['zone']
w, s = pl['wco'], pl['s']
loops_w, loop_tot = pl['loops_w'], pl['loop_tot']
starts = np.concatenate([[0], np.cumsum(loop_tot)[:-1]])
MOVING, CAPS = {3, 4, 5, 6}, {7, 8, 9}
edge_faces = defaultdict(list)
for f, (a0, t) in enumerate(zip(starts, loop_tot)):
    p = loops_w[a0:a0 + t]
    for i in range(t):
        a, b = int(p[i]), int(p[(i + 1) % t])
        if a != b:
            edge_faces[(min(a, b), max(a, b))].append(f)
bv = set()
per_pair = defaultdict(set)
for e, fs in edge_faces.items():
    zs = {int(zone[f]) for f in fs} - CAPS
    if len(zs) == 2 and zs & MOVING:
        bv.update(e)
        per_pair[tuple(sorted(zs))].update(e)
tree = cKDTree(w)
smax = np.array([s[n].max() for n in tree.query_ball_point(w, 0.003)])
gb = (s > 0.005) & (s >= 0.7 * smax)
bidx = np.array(sorted(bv))
on = gb[bidx]
gtree = cKDTree(w[np.nonzero(gb)[0]])
off, _ = gtree.query(w[bidx])
res = {'border_vertices': int(len(bidx)), 'on_groove_bottom': int(on.sum()),
       'percent_on_groove_bottom': round(float(100.0 * on.mean()), 1),
       'offset_to_groove_bottom_mm_mean': round(float(off.mean()) * 1000, 3),
       'offset_to_groove_bottom_mm_p95': round(float(np.percentile(off, 95)) * 1000, 3),
       'offset_to_groove_bottom_mm_max': round(float(off.max()) * 1000, 3),
       'per_zone_pair_percent': {f'{a}-{b}': round(float(100 * gb[np.array(sorted(v))].mean()), 1)
                                 for (a, b), v in sorted(per_pair.items())}}
json.dump(res, open(sys.argv[3], 'w'), indent=1)
print('CUTSTATS', res)
