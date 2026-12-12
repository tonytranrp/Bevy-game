"""Summary of the plate k search (system Python):

    python -B pelvis_ksum.py KSWEEP_DIR OUT.json

Per k (both plates and all three axes at k) and per test (flex / abd / rot poses of the left leg, GAME views):
summed crossing px of pairs involving the side plate / the back plate, gap px (fill surfaces + back faces seen
through), and the score = crossing + gap per plate. Chooses, per plate and per axis, the k with the lowest score
(crossing first: gaps are filled and textured, crossings are not).
"""

import glob
import json
import os
import re
import sys

out = {'per_k': {}, 'choice': {}}
for path in sorted(glob.glob(os.path.join(sys.argv[1], 'k*.log'))):
    k = float(re.search(r'k([0-9.]+)\.log$', path).group(1).rstrip('.'))
    rows = [json.loads(line[4:]) for line in open(path) if line.startswith('ROW ')]
    if len(rows) < 21:
        continue
    per = {}
    for axis, key in (('flex', 'Hip_Flex'), ('abd', 'Hip_Abd'), ('rot', 'Hip_Rot')):
        rs = [r for r in rows if r['test'].startswith(f'S_{key}')]
        per[axis] = {
            'poses': len(rs),
            'cross_side': sum(r['G_cross_side'] for r in rs), 'cross_back': sum(r['G_cross_back'] for r in rs),
            'cross_motor': sum(r['G_cross_motor'] for r in rs), 'cross_all': sum(r['G_cross'] for r in rs),
            'gap': sum(r['G_fill'] + r['G_back'] for r in rs),
            'max_cross_pose': max(r['G_cross'] for r in rs),
        }
    out['per_k'][k] = per
ks = sorted(out['per_k'])
for plate in ('side', 'back'):
    for axis in ('flex', 'abd', 'rot'):
        best = min(ks, key=lambda k: (out['per_k'][k][axis][f'cross_{plate}'] + 0.25 * out['per_k'][k][axis]['gap'], k))
        out['choice'][f'{plate}.{axis}'] = best
print('k    | flex: side back motor gap | abd: side back gap | rot: side back gap')
for k in ks:
    p = out['per_k'][k]
    print(f"{k:4.2f} | {p['flex']['cross_side']:6d} {p['flex']['cross_back']:6d} {p['flex']['cross_motor']:5d} "
          f"{p['flex']['gap']:6d} | {p['abd']['cross_side']:5d} {p['abd']['cross_back']:5d} {p['abd']['gap']:6d} | "
          f"{p['rot']['cross_side']:5d} {p['rot']['cross_back']:5d} {p['rot']['gap']:6d}")
print('CHOICE', out['choice'])
json.dump(out, open(sys.argv[2], 'w'), indent=1)
