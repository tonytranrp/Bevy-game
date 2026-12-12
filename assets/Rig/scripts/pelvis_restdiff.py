"""Rest-look comparison, step 1 (headless Blender, Workbench texture = deterministic):

    blender -b BLEND --python pelvis_restdiff.py -- OUT_DIR

Renders the rest pose from the GAME cameras (24 views) and the CLOSE cameras (16 views), 1280 x 720, with a
flat background, into OUT_DIR/<GAME|CLOSE>_y<yaw>_p<pitch>.png. Step 2 (system Python):

    python -B pelvis_restdiff.py compare BEFORE_DIR AFTER_DIR OUT.json
"""

import json
import os
import sys


def render(out):
    import bpy
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import pelvis_common as pc
    os.makedirs(out, exist_ok=True)
    pc.clear_pose()
    bpy.context.view_layer.update()
    pc.setup_render('WORKBENCH', (1280, 720))
    sc = bpy.context.scene
    sc.display.shading.background_type = 'VIEWPORT'
    sc.display.shading.background_color = (0.0, 0.0, 0.0)
    sc.render.film_transparent = True
    cam = pc.ensure_camera('_rd_cam', 50)
    for kind, dist, pitches in (('GAME', pc.GAME_DIST, (-10, 10, 35)), ('CLOSE', pc.CLOSE_DIST, (-10, 10))):
        for p in pitches:
            for y in range(0, 360, 45):
                pc.aim(cam, pc.view_eye(pc.GAME_TARGET, dist, y, p), pc.GAME_TARGET)
                pc.render_to(os.path.join(out, f'{kind}_y{y:03d}_p{p:+03d}.png'))
    print('RESTDIFF rendered')


def compare(a_dir, b_dir, out):
    import numpy as np
    from PIL import Image
    res = {}
    for name in sorted(os.listdir(a_dir)):
        if not name.endswith('.png') or not os.path.exists(os.path.join(b_dir, name)):
            continue
        a = np.asarray(Image.open(os.path.join(a_dir, name)).convert('RGBA'), dtype=np.int16)
        b = np.asarray(Image.open(os.path.join(b_dir, name)).convert('RGBA'), dtype=np.int16)
        char = (a[..., 3] > 0) | (b[..., 3] > 0)
        diff = np.abs(a[..., :3] - b[..., :3]).max(axis=2) > 8
        res[name] = {'char_px': int(char.sum()), 'changed_px': int((diff & char).sum()),
                     'percent': round(float(100.0 * (diff & char).sum() / max(char.sum(), 1)), 4)}
    tot_c = sum(r['char_px'] for r in res.values())
    tot_d = sum(r['changed_px'] for r in res.values())
    summary = {'views': len(res), 'changed_percent_all': round(100.0 * tot_d / max(tot_c, 1), 4),
               'max_view_percent': max(r['percent'] for r in res.values()), 'per_view': res}
    json.dump(summary, open(out, 'w'), indent=1)
    print('RESTDIFF', summary['views'], 'views, changed', summary['changed_percent_all'], '% of character px, max view',
          summary['max_view_percent'], '%')


if __name__ == '__main__':
    if '--' in sys.argv:
        render(sys.argv[sys.argv.index('--') + 1])
    elif len(sys.argv) > 1 and sys.argv[1] == 'compare':
        compare(sys.argv[2], sys.argv[3], sys.argv[4])
