"""Gate summary of pelvis_verify.py CSVs (system Python; round 4):

    python -B pelvis_v73_summary.py OUT.json LABEL=CSV[,CSV...] [LABEL=...]

Per label and test (sweep, cycle or combined pose): rows, GAME / CLOSE crossing median and max, see-through (back)
max GAME / CLOSE, grey max, raw cap max, stretch max, drum_miss max (L, R), deepest visible crossing (mm), flips max;
for sweeps the clean ranges around 0 where GAME crossing <= 15 px (G2) and where see-through <= 50 px (G3, GAME and
CLOSE). Prints one line per test and writes everything to OUT.json.
"""

import csv
import json
import statistics
import sys


def num(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


def clean_range(rows, ok):
    """Contiguous range around 0 (the pose value nearest 0) where ok(row) holds."""
    rows = sorted(rows, key=lambda r: num(r['value']))
    vals = [num(r['value']) for r in rows]
    if not vals:
        return None
    i0 = min(range(len(vals)), key=lambda i: abs(vals[i]))
    if not ok(rows[i0]):
        return None
    lo = hi = i0
    while lo > 0 and ok(rows[lo - 1]):
        lo -= 1
    while hi < len(rows) - 1 and ok(rows[hi + 1]):
        hi += 1
    return [vals[lo], vals[hi]]


def mx(rows, key):
    v = [num(r.get(key)) for r in rows if num(r.get(key)) is not None]
    return max(v) if v else None


def med(rows, key):
    v = [num(r.get(key)) for r in rows if num(r.get(key)) is not None]
    return statistics.median(v) if v else None


def main():
    out = {}
    for arg in sys.argv[2:]:
        label, paths = arg.split('=', 1)
        tests = {}
        for p in paths.split(','):
            for r in csv.DictReader(open(p)):
                tests.setdefault(r['test'], []).append(r)
        res = {}
        for t, rows in tests.items():
            close = any(num(r.get('C_px')) for r in rows)
            d = {'rows': len(rows),
                 'G_cross_med': med(rows, 'G_cross'), 'G_cross_max': mx(rows, 'G_cross'),
                 'C_cross_med': med(rows, 'C_cross') if close else None,
                 'C_cross_max': mx(rows, 'C_cross') if close else None,
                 'G_back_max': mx(rows, 'G_back'), 'C_back_max': mx(rows, 'C_back') if close else None,
                 'grey_max': max(mx(rows, 'G_grey') or 0, mx(rows, 'C_grey') or 0),
                 'cap_max': max(mx(rows, 'G_cap') or 0, mx(rows, 'C_cap') or 0),
                 'stretch_max': mx(rows, 'stretch'), 'drum_L_max': mx(rows, 'drum_miss_L'),
                 'drum_R_max': mx(rows, 'drum_miss_R'), 'depth_vis_max_mm': mx(rows, 'depth_vis_mm'),
                 'flips_max': mx(rows, 'flips')}
            if t.startswith('S_'):
                d['clean_G2'] = clean_range(rows, lambda r: num(r['G_cross']) <= 15)
                d['clean_G3'] = clean_range(rows, lambda r: num(r['G_back']) <= 50 and (
                    not close or num(r['C_back']) <= 50))
                worst = max(rows, key=lambda r: num(r['G_cross']))
                d['worst_cross_at'] = num(worst['value'])
                d['worst_cross_pairs'] = worst.get('pairs', '')
            res[t] = d
            print(f"{label:6s} {t:28s} n={d['rows']:3d} Gx {d['G_cross_med']}/{d['G_cross_max']} "
                  f"Cx {d['C_cross_med']}/{d['C_cross_max']} back G {d['G_back_max']} C {d['C_back_max']} "
                  f"grey {d['grey_max']} drum {d['drum_L_max']}/{d['drum_R_max']} depth {d['depth_vis_max_mm']} "
                  f"G2 {d.get('clean_G2')} G3 {d.get('clean_G3')}")
        out[label] = res
    json.dump(out, open(sys.argv[1], 'w'), indent=1)


if __name__ == '__main__':
    main()
