"""Before / after summary of the pelvis verifier logs (system Python):

    python -B pelvis_summary.py OUT.json LABEL=LOG [LABEL=LOG ...]

Per test (sweep or cycle): rows, GAME crossing median / max px, back-face (see-through) median / max, fill px max,
grey px max, raw cap px max, stretch max, and the clean range = the contiguous range around 0 (sweeps) where GAME
crossing <= 15 px (gate 7.3). Also writes one CSV per label next to OUT.json.
"""

import json
import os
import statistics
import sys

KEYS = ['test', 'value', 'G_px', 'G_cross', 'G_cross_side', 'G_cross_back', 'G_cross_motor', 'G_back', 'G_fill',
        'G_grey', 'G_cap', 'C_px', 'C_cross', 'C_back', 'C_fill', 'C_grey', 'C_cap', 'stretch', 'pairs']


def rows_of(path):
    return [json.loads(line[4:]) for line in open(path) if line.startswith('ROW ')]


def clean_range(rs, gate=15):
    rs = sorted(rs, key=lambda r: r['value'])
    vals = [r['value'] for r in rs]
    if not vals:
        return None
    i0 = min(range(len(vals)), key=lambda i: abs(vals[i]))
    if rs[i0]['G_cross'] > gate:
        return None
    lo = hi = i0
    while lo > 0 and rs[lo - 1]['G_cross'] <= gate:
        lo -= 1
    while hi < len(rs) - 1 and rs[hi + 1]['G_cross'] <= gate:
        hi += 1
    return [vals[lo], vals[hi]]


out = {}
for arg in sys.argv[2:]:
    label, path = arg.split('=', 1)
    rows = rows_of(path)
    with open(os.path.join(os.path.dirname(sys.argv[1]), f'{label}.csv'), 'w') as f:
        f.write(','.join(KEYS) + '\n')
        for r in rows:
            f.write(','.join(str(r.get(k, '')).replace(',', ';') for k in KEYS) + '\n')
    tests = {}
    for r in rows:
        tests.setdefault(r['test'].split(':')[0], []).append(r)
    res = {}
    for t, rs in tests.items():
        g = [r['G_cross'] for r in rs]
        res[t] = {'rows': len(rs), 'G_cross_median': statistics.median(g), 'G_cross_max': max(g),
                  'G_back_median': statistics.median(r['G_back'] for r in rs),
                  'G_back_max': max(r['G_back'] for r in rs), 'G_fill_max': max(r.get('G_fill', 0) for r in rs),
                  'G_grey_max': max(r['G_grey'] for r in rs), 'G_cap_max': max(r['G_cap'] for r in rs),
                  'C_cross_max': max(r.get('C_cross', 0) for r in rs), 'stretch_max': max(r['stretch'] for r in rs),
                  'clean_range_G15': clean_range(rs) if t.startswith('S_') else None}
    out[label] = res
    for t, v in res.items():
        print(f"{label:14s} {t:22s} n{v['rows']:4d} cross med {v['G_cross_median']:6.0f} max {v['G_cross_max']:5d} "
              f"back max {v['G_back_max']:5d} grey {v['G_grey_max']:4d} cap {v['G_cap_max']:3d} "
              f"stretch {v['stretch_max']:.3f} clean {v['clean_range_G15']}")
json.dump(out, open(sys.argv[1], 'w'), indent=1)
