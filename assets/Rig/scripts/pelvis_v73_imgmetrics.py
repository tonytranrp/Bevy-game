"""Image metrics of the round-4 picture ladder (system Python + numpy + Pillow + scipy if present):

    python -I -B pelvis_v73_imgmetrics.py DIR OUT.csv [--thr 0.045] [--keep-png]

Per RGBA PNG of `pelvis_v73_renders.py` (transparent film):
- opaque_px: character pixels (alpha > 0.5);
- dark_px: opaque pixels with luminance (Rec. 709 on the 0..1 display values) below THR, the armour's darkest
  painted value (rest renders: the painted armour's 1st percentile, LOG round 4);
- blob_px / largest_blob: dark pixels in 4-connected components of at least A = 30 x zoom^2 px (a "black blob":
  a dark fill showing, not a thin seam line); seam lines are thin and never reach A.
Writes the CSV, then each PNG as JPEG (quality 85) composited on the studio background, and deletes the PNG unless
--keep-png. Names: `<spot>_<pose>_<view>_<zoom>x`, `GAME_<pose>_y<yaw>`, `CLOSE_<pose>_<view>`.
"""

import os
import sys

import numpy as np
from PIL import Image

BG = np.array([24, 25, 29], dtype=np.float64)


def components(mask):
    """Sizes of the 4-connected components of a boolean image (label array, sizes)."""
    try:
        from scipy import ndimage
        lab, n = ndimage.label(mask)
        sizes = np.bincount(lab.ravel())
        sizes[0] = 0
        return lab, sizes
    except ImportError:
        h, w = mask.shape
        lab = np.zeros((h, w), np.int32)
        sizes = [0]
        cur = 0
        for y0, x0 in zip(*np.nonzero(mask)):
            if lab[y0, x0]:
                continue
            cur += 1
            stack = [(y0, x0)]
            lab[y0, x0] = cur
            cnt = 0
            while stack:
                y, x = stack.pop()
                cnt += 1
                for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                    if 0 <= yy < h and 0 <= xx < w and mask[yy, xx] and not lab[yy, xx]:
                        lab[yy, xx] = cur
                        stack.append((yy, xx))
            sizes.append(cnt)
        return lab, np.array(sizes)


def parse(name):
    stem = os.path.splitext(name)[0]
    parts = stem.split('_')
    if parts[0] in ('GAME', 'CLOSE'):
        return parts[0], '_'.join(parts[1:-1]), parts[-1], 1
    zoom = int(parts[-1].rstrip('x'))
    return parts[0], '_'.join(parts[1:-2]), parts[-2], zoom


def main():
    d, out = sys.argv[1], sys.argv[2]
    thr = float(sys.argv[sys.argv.index('--thr') + 1]) if '--thr' in sys.argv else 0.045
    keep = '--keep-png' in sys.argv
    rows = []
    for name in sorted(os.listdir(d)):
        if not name.endswith('.png'):
            continue
        path = os.path.join(d, name)
        im = np.asarray(Image.open(path).convert('RGBA'), dtype=np.float64) / 255.0
        a = im[..., 3]
        rgb = im[..., :3]
        lum = rgb @ np.array([0.2126, 0.7152, 0.0722])
        opaque = a > 0.5
        dark = opaque & (lum < thr)
        spot, pose, view, zoom = parse(name)
        area = 30 * zoom * zoom
        _, sizes = components(dark)
        big = sizes[sizes >= area]
        rows.append((os.path.splitext(name)[0], spot, pose, view, zoom, int(opaque.sum()), int(dark.sum()),
                     int(big.sum()), int(sizes.max()) if len(sizes) else 0))
        comp = rgb * a[..., None] * 255.0 + BG * (1.0 - a[..., None])
        Image.fromarray(np.clip(comp, 0, 255).astype(np.uint8)).save(os.path.splitext(path)[0] + '.jpg', quality=85)
        if not keep:
            os.remove(path)
    new = not os.path.exists(out)
    with open(out, 'a') as f:
        if new:
            f.write('image,spot,pose,view,zoom,opaque_px,dark_px,blob_px,largest_blob\n')
        for r in rows:
            f.write(','.join(str(x) for x in r) + '\n')
    print('IMGMETRICS', len(rows), 'images, thr', thr, '->', out)


if __name__ == '__main__':
    main()
