"""Contact sheets and crops for the v7 pelvis pictures (system Python + Pillow, not Blender):

    python -I -B pelvis_sheet.py sheet OUT.jpg COLS WIDTH IMG [IMG ...]        # grid, each cell WIDTH px wide, labelled
    python -I -B pelvis_sheet.py pair OUT.jpg WIDTH LEFT RIGHT [LEFT RIGHT ...]  # before | after rows
    python -I -B pelvis_sheet.py crop OUT.png IMG X0 Y0 X1 Y1 SCALE              # zoom crop (nearest x SCALE)
    python -I -B pelvis_sheet.py triple OUT.jpg WIDTH A B C [A B C ...]         # old | v7 | v7.1 rows
"""

import os
import sys

from PIL import Image, ImageDraw


def label(img, text):
    d = ImageDraw.Draw(img)
    d.rectangle((0, 0, 8 + 6 * len(text), 14), fill=(0, 0, 0))
    d.text((4, 2), text, fill=(255, 255, 0))
    return img


def cell(path, width):
    im = Image.open(path).convert('RGB')
    h = round(im.height * width / im.width)
    im = im.resize((width, h), Image.LANCZOS)
    return label(im, os.path.splitext(os.path.basename(path))[0])


def sheet(out, cols, width, paths):
    cells = [cell(p, width) for p in paths]
    h = max(c.height for c in cells)
    rows = (len(cells) + cols - 1) // cols
    canvas = Image.new('RGB', (cols * width, rows * h), (20, 20, 20))
    for i, c in enumerate(cells):
        canvas.paste(c, ((i % cols) * width, (i // cols) * h))
    canvas.save(out, quality=88)


def pair(out, width, paths):
    rows = list(zip(paths[0::2], paths[1::2]))
    cells = [(cell(a, width), cell(b, width)) for a, b in rows]
    h = max(max(a.height, b.height) for a, b in cells)
    canvas = Image.new('RGB', (2 * width + 4, len(cells) * h), (200, 0, 0))
    for i, (a, b) in enumerate(cells):
        canvas.paste(a, (0, i * h))
        canvas.paste(b, (width + 4, i * h))
    canvas.save(out, quality=88)


def triple(out, width, paths):
    """Rows of three (old | v7 | v7.1), separated by red bars."""
    rows = list(zip(paths[0::3], paths[1::3], paths[2::3]))
    cells = [[cell(p, width) for p in r] for r in rows]
    h = max(max(c.height for c in r) for r in cells)
    canvas = Image.new('RGB', (3 * width + 8, len(cells) * h), (200, 0, 0))
    for i, r in enumerate(cells):
        for j, c in enumerate(r):
            canvas.paste(c, (j * (width + 4), i * h))
    canvas.save(out, quality=88)


def crop(out, path, x0, y0, x1, y1, scale):
    im = Image.open(path).convert('RGB').crop((x0, y0, x1, y1))
    im = im.resize(((x1 - x0) * scale, (y1 - y0) * scale), Image.LANCZOS)
    im.save(out)


if __name__ == '__main__':
    mode, out = sys.argv[1], sys.argv[2]
    if mode == 'sheet':
        sheet(out, int(sys.argv[3]), int(sys.argv[4]), sys.argv[5:])
    elif mode == 'pair':
        pair(out, int(sys.argv[3]), sys.argv[4:])
    elif mode == 'triple':
        triple(out, int(sys.argv[3]), sys.argv[4:])
    elif mode == 'crop':
        crop(out, sys.argv[3], *map(int, sys.argv[4:8]), int(sys.argv[8]))
    print('WROTE', out)
