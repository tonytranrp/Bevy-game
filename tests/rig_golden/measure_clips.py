"""Offline measurements of the Sentinel rig clips, for `assets/config/character.ron` and the capsule sizes.

Run from the repository root (needs the real Git LFS glb, ~155 MB; standard library only):

    python -I -B tests/rig_golden/measure_clips.py [assets/Rig/export/Sentinel_Rig.glb]

Prints:
- the rest bounds of the whole character (height above the soles, half widths) and the rest sole height;
- per leg cycle: the Root bone's translation range (vertical = the feet-on-ground offsets, horizontal = root
  motion), the lowest skinned sole point of each foot per keyframe (contact = within CONTACT_MM of the
  ground), the contact (touch-down) keyframes as clip phases, and the ground speed the cycle was authored
  for (stance foot sliding backward in the character frame) with the stride per cycle.

The sole points are linear-blend-skinned samples of the foot, heel and toe parts (the same parts
`tools/part-viewer/leg_rig.html` samples for its feet-on-ground check).
"""

import math
import os
import re
import sys

# `python -I` does not put the script's folder on the path: add it (our own module only).
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gltf_rig import Glb, Pose, SkinSamples, m_from_trs, m_mul, m_point

GLB = sys.argv[1] if len(sys.argv) > 1 else 'assets/Rig/export/Sentinel_Rig.glb'
FOOT_PARTS = re.compile(r'^(Left|Right)_(06_Foot|07_Heel|Toe_\w+_(01_Base|02_Tip))')
SAMPLES_PER_MESH = 220
CONTACT_MM = 3.0
CYCLES = ['Leg_Cycle_Walk', 'Leg_Cycle_Run', 'Leg_Cycle_Idle', 'Leg_Cycle_Crouch', 'Leg_Cycle_JumpTuck',
          'Leg_Cycle_Land', 'Leg_Cycle_HighStep', 'Leg_Cycle_Kneel', 'Leg_Cycle_Sit',
          'Loco_Walk', 'Loco_Run', 'Loco_Sprint']


def main():
    glb = Glb(GLB)
    feet = {'Left': [], 'Right': []}
    for index, node in enumerate(glb.nodes):
        name = node.get('name', '')
        if 'skin' in node and FOOT_PARTS.match(name):
            feet[name.split('_', 1)[0]].append(SkinSamples(glb, index, SAMPLES_PER_MESH))
    root = glb.by_name['Root']

    def all_points(pose):
        """Per foot: every skinned sole sample (x, y, z), in a fixed order."""
        return {side: [p for mesh in meshes for p in mesh.skinned(pose)] for side, meshes in feet.items()}

    def soles(pose):
        """Per foot: the lowest skinned point (x, y, z)."""
        return {side: min(points, key=lambda p: p[1]) for side, points in all_points(pose).items()}

    rest_pose = Pose(glb, glb.rest)
    rest_soles = soles(rest_pose)
    ground = min(p[1] for p in rest_soles.values())
    print(f'rest sole y = {ground:.4f} m (left {rest_soles["Left"][1]:.4f}, right {rest_soles["Right"][1]:.4f})')

    # Rest bounds of every mesh (accessor min/max corners through the node's rest world matrix; skinned
    # meshes are in bind space = rest).
    lo = [math.inf] * 3
    hi = [-math.inf] * 3
    for index, node in enumerate(glb.nodes):
        if 'mesh' not in node:
            continue
        world = (1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0) if 'skin' in node else rest_pose.world(index)
        for prim in glb.json['meshes'][node['mesh']]['primitives']:
            acc = glb.json['accessors'][prim['attributes']['POSITION']]
            for cx in (acc['min'][0], acc['max'][0]):
                for cy in (acc['min'][1], acc['max'][1]):
                    for cz in (acc['min'][2], acc['max'][2]):
                        p = m_point(world, (cx, cy, cz))
                        for k in range(3):
                            lo[k] = min(lo[k], p[k])
                            hi[k] = max(hi[k], p[k])
    print(f'rest bounds x {lo[0]:.3f}..{hi[0]:.3f}  y {lo[1]:.3f}..{hi[1]:.3f}  z {lo[2]:.3f}..{hi[2]:.3f}')
    print(f'height above the soles = {hi[1] - ground:.3f} m; half width x = {max(-lo[0], hi[0]):.3f}, '
          f'depth z = {lo[2]:.3f}..{hi[2]:.3f}')

    for name in CYCLES:
        clip = glb.clip(name)
        times = clip.keyframe_times()
        period = clip.end - clip.start
        rows = []
        for t in times:
            pose = Pose(glb, lambda index, t=t: clip.local(glb, index, t))
            rt = clip.local(glb, root, t)[0]
            points = all_points(pose)
            rows.append((t, rt, {side: min(ps, key=lambda p: p[1]) for side, ps in points.items()}, points))
        rx = [r[1][0] for r in rows]
        ry = [r[1][1] for r in rows]
        rz = [r[1][2] for r in rows]
        print(f'\n{name}: keys {len(times)} from {clip.start:.4f} to {clip.end:.4f} s (cycle {period:.4f} s)')
        print(f'  Root x {min(rx):+.4f}..{max(rx):+.4f}  y {min(ry):+.4f}..{max(ry):+.4f}  z {min(rz):+.4f}..{max(rz):+.4f}')
        low = min(min(s[1] for s in r[2].values()) for r in rows)
        print(f'  lowest sole over the clip: {(low - ground) * 1000:+.1f} mm vs rest')
        for side in ('Left', 'Right'):
            heights = [(r[2][side][1] - ground) * 1000 for r in rows]
            contact = [h <= CONTACT_MM for h in heights]
            downs = [i for i in range(len(rows)) if contact[i] and not contact[i - 1]]
            phases = [round((rows[i][0] - clip.start) / period, 4) for i in downs]
            print(f'  {side}: sole mm ' + ' '.join(f'{h:.0f}' for h in heights))
            print(f'  {side}: touch-down keyframes {downs} -> phases {phases}')
            # Stance slide: in each run of >= 3 contact keyframes, follow the one sole sample that is lowest
            # in the middle of the run while it stays within CONTACT_MM of the ground, and fit its z velocity
            # (least squares). An in-place cycle slides the planted foot backward at the authored ground speed.
            runs, start = [], None
            for i, c in enumerate(contact + [False]):
                if c and start is None:
                    start = i
                elif not c and start is not None:
                    if i - start >= 3:
                        runs.append((start, i - 1))
                    start = None
            fits = []
            for a, b in runs:
                mid = (a + b) // 2
                vertex = min(range(len(rows[mid][3][side])), key=lambda k: rows[mid][3][side][k][1])
                samples = [(rows[i][0], rows[i][3][side][vertex][2]) for i in range(a, b + 1)
                           if (rows[i][3][side][vertex][1] - ground) * 1000 <= CONTACT_MM]
                if len(samples) < 3:
                    continue
                mt = sum(t for t, _ in samples) / len(samples)
                mz = sum(z for _, z in samples) / len(samples)
                slope = sum((t - mt) * (z - mz) for t, z in samples) / sum((t - mt) ** 2 for t, _ in samples)
                fits.append((a, b, len(samples), -slope))
            for a, b, n, speed in fits:
                print(f'  {side}: stance keys {a}..{b}: planted sample slides at {speed:.3f} m/s (n {n}) '
                      f'-> stride per cycle {speed * period:.3f} m')


if __name__ == '__main__':
    main()
