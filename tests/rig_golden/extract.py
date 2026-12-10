"""Extracts the rig golden fixture `tests/rig_golden/leg_cycles.ron` from the Git LFS glb, so the golden test
(`src/sdk/animation/rig/golden.rs`) runs without the 155 MB file (CI has no LFS binaries).

Run from the repository root after the rig export changes (standard library only):

    python -I -B tests/rig_golden/extract.py [assets/Rig/export/Sentinel_Rig.glb]

What it writes, for every `Leg_Cycle_*` and `Loco_*` clip:
- 12 samples at keyframe times (spread evenly over the clip's keyframes) and 4 samples halfway between the
  keyframes where a knee moves fastest (where the clips' linear interpolation of the non-linear knee link
  is furthest from the live follower);
- per sample: the Root bone's translation and, for both legs, every main joint, helper and knee link bone's
  local rotation as a delta from its rest rotation (`rest^-1 * q`, sign-normalised so w >= 0; stored as
  x, y, z with w = sqrt(1 - x^2 - y^2 - z^2)), sampled exactly like glTF says (LINEAR = slerp, STEP);
- once: the rest local rotation, translation and parent of every node on those bones' chains (the test
  rebuilds the rest world rotations, and so the local axes, with the same code the game uses; the foot IK
  tests rebuild the real leg geometry from the translations).
"""

import json
import os
import sys

# `python -I` does not put the script's folder on the path: add it (our own module only).
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gltf_rig import Glb, q_conj, q_mul  # noqa: E402

GLB = sys.argv[1] if len(sys.argv) > 1 else 'assets/Rig/export/Sentinel_Rig.glb'
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'leg_cycles.ron')
KEY_SAMPLES = 12
BETWEEN_SAMPLES = 4
SIDES = ('L', 'R')


def leg_bones(rig_json, side):
    """Main joints, helpers and the moving link bone of one leg, in the JSON's order."""
    out = []
    for bone in rig_json['bones']:
        name = bone['name']
        key = name.rsplit('.', 1)[0]
        if bone.get('axis_world_gltf') and (key == 'Knee_Link_Upper' or (bone.get('rig_axis') and not key.startswith('Knee_Link'))):
            out.append(name)
    out.extend(sorted(rig_json['helpers_v6']))
    return out


def number(v, digits):
    """Fixed `digits` decimals, trailing zeros dropped (at least one decimal kept, so RON reads a float)."""
    text = f'{v:.{digits}f}'.rstrip('0')
    text = text + '0' if text.endswith('.') else text
    return '0.0' if text in ('-0.0', '0.0') else text


def fmt(values, digits):
    return '(' + ', '.join(number(v, digits) for v in values) + ')'


def main():
    glb = Glb(GLB)
    here = os.path.dirname(os.path.abspath(__file__))
    rig_dir = os.path.join(here, '..', '..', 'assets', 'Rig')
    bones = []
    for side, file in zip(SIDES, ('leg_left_joints.json', 'leg_right_joints.json')):
        with open(os.path.join(rig_dir, file), encoding='utf-8') as f:
            bones.extend(leg_bones(json.load(f), side))
    nodes = [glb.by_name[name] for name in bones]
    root = glb.by_name['Root']
    knees = [glb.by_name['Knee.L'], glb.by_name['Knee.R']]

    chain_nodes = []
    for node in nodes + [root]:
        for index in glb.chain(node):
            if index not in chain_nodes:
                chain_nodes.append(index)

    lines = ['// Rig golden fixture: written by tests/rig_golden/extract.py from assets/Rig/export/Sentinel_Rig.glb.',
             '// Do not edit by hand; rerun the script after a rig export. Read by src/sdk/animation/rig/golden.rs.',
             '(', '    version: 1,', '    rest: [']
    for index in chain_nodes:
        parent = glb.parent.get(index)
        parent_name = f'Some("{glb.name(parent)}")' if parent is not None else 'None'
        lines.append(f'        (name: "{glb.name(index)}", parent: {parent_name}, rotation: {fmt(glb.rest(index)[1], 8)}, translation: {fmt(glb.rest(index)[0], 6)}),')
    lines.append('    ],')
    lines.append('    bones: [' + ', '.join(f'"{name}"' for name in bones) + '],')
    lines.append('    clips: [')
    for name in sorted(n for n in glb.animations if n.startswith(('Leg_Cycle_', 'Loco_'))):
        clip = glb.clip(name)
        keys = clip.keyframe_times()
        picks = sorted({round(i * (len(keys) - 1) / (KEY_SAMPLES - 1)) for i in range(KEY_SAMPLES)})
        times = [(keys[i], True) for i in picks]

        def knee_motion(i):
            return max(abs(clip.local(glb, k, keys[i + 1])[1][0] - clip.local(glb, k, keys[i])[1][0]) for k in knees)

        fastest = sorted(range(len(keys) - 1), key=knee_motion, reverse=True)[:BETWEEN_SAMPLES]
        times.extend(((keys[i] + keys[i + 1]) / 2.0, False) for i in sorted(fastest))
        lines.append(f'        (name: "{name}", start: {clip.start:.6f}, end: {clip.end:.6f}, samples: [')
        for time, keyframe in times:
            deltas = []
            for node in nodes:
                rest = glb.rest(node)[1]
                d = q_mul(q_conj(rest), clip.local(glb, node, time)[1])
                if d[3] < 0.0:
                    d = tuple(-c for c in d)
                deltas.append(fmt(d[:3], 6))
            root_t = clip.local(glb, root, time)[0]
            lines.append(f'            (time: {time:.6f}, keyframe: {str(keyframe).lower()}, root: {fmt(root_t, 6)}, delta: [{", ".join(deltas)}]),')
        lines.append('        ]),')
    lines.append('    ],')
    lines.append(')')
    text = '\n'.join(lines) + '\n'
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)
    print(f'wrote {OUT}: {len(text)} bytes, {len(bones)} bones, {len(chain_nodes)} rest nodes')


if __name__ == '__main__':
    main()
