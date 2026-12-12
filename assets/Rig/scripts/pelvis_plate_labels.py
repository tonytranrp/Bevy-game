"""Draws plate label numbers on the ortho plate renders (system Python + numpy + Pillow):

    python -B pelvis_plate_labels.py DIR
"""

import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

d = sys.argv[1]
z = np.load(os.path.join(d, 'plates.npz'))
proj = json.load(open(os.path.join(d, 'proj.json')))
cent, nmean, nf = z['cent'], z['nmean'], z['nfaces']
for name, p in proj.items():
    path = os.path.join(d, f'plates_{name}.png')
    if not os.path.exists(path):
        continue
    im = Image.open(path).convert('RGB')
    dr = ImageDraw.Draw(im)
    c, r, u, f, m = (np.array(p[k]) if k != 'm_per_px' else p[k] for k in ('center', 'right', 'up', 'fwd', 'm_per_px'))
    for i in range(len(cent)):
        if nf[i] < 20 or nmean[i] @ f > -0.2:
            continue
        x = 640 + ((cent[i] - c) @ r) / m
        y = 360 - ((cent[i] - c) @ u) / m
        if 0 <= x < 1280 and 0 <= y < 720:
            dr.rectangle((x - 2, y - 2, x + 22, y + 11), fill=(0, 0, 0))
            dr.text((x, y), str(i), fill=(255, 255, 0))
    im.save(os.path.join(d, f'lab_{name}.png'))
print('LABELLED', len(cent))
