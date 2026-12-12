"""Snaps every zone border onto the groove bottom (system Python + numpy + scipy):

    python -B pelvis_refine.py PLATES_DIR ZONES_IN.npz ZONES_OUT.npz

The watershed gives face-majority borders that zigzag across the groove. For each pair of touching zones (at least
one moving), every open border polyline is re-routed by a shortest path along mesh edges inside a 7 mm corridor
around it, with edge cost = length x (1 + 12 (1 - q)), q = groove score / local groove maximum (clipped 0..1), from
the same two end vertices. The corridor faces are then re-assigned by flood fill on each side of the new path.
Closed border loops (no end vertex) are cut open at their lowest-score vertex and routed as a loop.
"""

import heapq
import sys
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

MOVING = {3, 4, 5, 6}
CAPS = {7, 8, 9}
CORRIDOR = 0.007

pl = np.load(sys.argv[1] + '/plates.npz')
zone = np.load(sys.argv[2])['zone'].copy()
w, s = pl['wco'], pl['s']
loops_w, loop_tot = pl['loops_w'], pl['loop_tot']
starts = np.concatenate([[0], np.cumsum(loop_tot)[:-1]])
polys = [loops_w[a:a + t] for a, t in zip(starts, loop_tot)]
fcent = pl['fcent']
nf = len(polys)

# local groove maximum within 3 mm (surface vertices only)
tree = cKDTree(w)
smax = np.array([s[n].max() for n in tree.query_ball_point(w, 0.003)])
q = np.clip(s / np.maximum(smax, 1e-6), 0, 1) * (s > 0.005)

edge_faces = defaultdict(list)
for f, p in enumerate(polys):
    k = len(p)
    for i in range(k):
        a, b = int(p[i]), int(p[(i + 1) % k])
        if a != b:
            edge_faces[(min(a, b), max(a, b))].append(f)


def border_edges(za, zb):
    out = []
    for e, fs in edge_faces.items():
        zs = {int(zone[f]) for f in fs}
        if zs == {za, zb}:
            out.append(e)
    return out


pairs = set()
for e, fs in edge_faces.items():
    zs = {int(zone[f]) for f in fs} - CAPS
    if len(zs) == 2 and zs & MOVING:
        pairs.add(tuple(sorted(zs)))

report = []
for za, zb in sorted(pairs):
    be = border_edges(za, zb)
    adj = defaultdict(list)
    for a, b in be:
        adj[a].append(b)
        adj[b].append(a)
    seen = set()
    comps = []
    for v in adj:
        if v in seen:
            continue
        comp, stack = [], [v]
        seen.add(v)
        while stack:
            x = stack.pop()
            comp.append(x)
            for y in adj[x]:
                if y not in seen:
                    seen.add(y)
                    stack.append(y)
        comps.append(comp)
    for comp in comps:
        if len(comp) < 6:
            continue
        ends = [v for v in comp if len(adj[v]) == 1]
        cpts = w[comp]
        ctree = cKDTree(cpts)
        d, _ = ctree.query(fcent)
        corr = np.nonzero((d < CORRIDOR) & np.isin(zone, [za, zb]))[0]
        cset = set(corr.tolist())
        cverts = set()
        for f in corr:
            cverts.update(int(x) for x in polys[f])
        g = defaultdict(list)
        for (a, b), fs in edge_faces.items():
            if a in cverts and b in cverts and any(f in cset for f in fs):
                L = float(np.linalg.norm(w[a] - w[b]))
                c = L * (1.0 + 12.0 * (1.0 - 0.5 * (q[a] + q[b])))
                g[a].append((b, c))
                g[b].append((a, c))
        if len(ends) >= 2:
            # the two ends farthest apart
            e_arr = np.array(ends)
            dd = np.linalg.norm(w[e_arr][:, None] - w[e_arr][None], axis=2)
            i, j = np.unravel_index(np.argmax(dd), dd.shape)
            src, dst = int(e_arr[i]), int(e_arr[j])
            loop = False
        else:
            # closed loop: split at the vertex of lowest q, route from its neighbour around back to it
            src = int(min(comp, key=lambda v: q[v]))
            dst = int(adj[src][0])
            loop = True
        dist = {src: 0.0}
        prev = {}
        heap = [(0.0, src)]
        banned_edge = (min(src, dst), max(src, dst)) if loop else None
        while heap:
            dcur, x = heapq.heappop(heap)
            if x == dst:
                break
            if dcur > dist.get(x, 1e9):
                continue
            for y, c in g[x]:
                if banned_edge and (min(x, y), max(x, y)) == banned_edge:
                    continue
                nd = dcur + c
                if nd < dist.get(y, 1e9):
                    dist[y] = nd
                    prev[y] = x
                    heapq.heappush(heap, (nd, y))
        if dst not in prev:
            report.append((za, zb, len(comp), 'no path'))
            continue
        path = [dst]
        while path[-1] != src:
            path.append(prev[path[-1]])
        pedges = {(min(a, b), max(a, b)) for a, b in zip(path[:-1], path[1:])}
        if loop:
            pedges.add(banned_edge)
        # flood fill the corridor faces from outside seeds, not crossing path edges
        face_adj = defaultdict(list)
        for e, fs in edge_faces.items():
            if e in pedges:
                continue
            fs2 = [f for f in fs if f in cset]
            for a in fs2:
                for b in fs2:
                    if a != b:
                        face_adj[a].append(b)
        # seeds: corridor faces adjacent (by an edge) to a non-corridor face of za / zb
        new = {}
        frontier = []
        for e, fs in edge_faces.items():
            ins = [f for f in fs if f in cset]
            outs = [f for f in fs if f not in cset and zone[f] in (za, zb)]
            if ins and outs and e not in pedges:
                for f in ins:
                    for o in outs:
                        if f not in new:
                            new[f] = int(zone[o])
                            frontier.append(f)
        while frontier:
            f = frontier.pop()
            for nb in face_adj[f]:
                if nb not in new:
                    new[nb] = new[f]
                    frontier.append(nb)
        changed = sum(1 for f, z in new.items() if zone[f] != z)
        for f, z in new.items():
            zone[f] = z
        qpath = np.array([q[v] for v in path])
        report.append((za, zb, len(comp), len(path), round(float((qpath >= 0.7).mean() * 100), 1), changed))

np.savez_compressed(sys.argv[3], zone=zone)
for r in report:
    print('REFINE', r)
