"""Structure check of the exported rig glb (system Python + numpy):

    python -B pelvis_glb_check.py assets/Rig/export/Sentinel_Rig.glb [OUT.json]

Reports: skins (count, joints), nodes / meshes / animations, textures / images / materials (after dedupe),
attribute sets of skinned primitives (JOINTS_0 / WEIGHTS_0 only = at most 4 influences), weight sums, every
v7 object present with its parent joint, and whether every animation has channels for the v7 plate bones.
"""

import json
import struct
import sys

import numpy as np

COMP = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NCOMP = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}


def load(path):
    data = open(path, 'rb').read()
    jl = struct.unpack('<I', data[12:16])[0]
    doc = json.loads(data[20:20 + jl])
    off = 20 + jl
    bl = struct.unpack('<I', data[off:off + 4])[0]
    return doc, data[off + 8:off + 8 + bl]


def accessor(doc, binc, i):
    a = doc['accessors'][i]
    bv = doc['bufferViews'][a['bufferView']]
    dt = COMP[a['componentType']]
    n = NCOMP[a['type']]
    start = bv.get('byteOffset', 0) + a.get('byteOffset', 0)
    stride = bv.get('byteStride', 0)
    item = np.dtype(dt).itemsize * n
    if stride and stride != item:
        raw = np.frombuffer(binc, dtype=np.uint8, count=stride * a['count'], offset=start).reshape(a['count'], stride)
        arr = raw[:, :item].copy().view(dt).reshape(a['count'], n)
    else:
        arr = np.frombuffer(binc, dtype=dt, count=a['count'] * n, offset=start).reshape(a['count'], n)
    if a.get('normalized'):
        arr = arr.astype(np.float64) / np.iinfo(dt).max
    return arr


def main():
    doc, binc = load(sys.argv[1])
    nodes = doc['nodes']
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get('children', []):
            parent[c] = i
    names = [n.get('name', '') for n in nodes]
    rep = {'skins': [(s.get('name'), len(s['joints'])) for s in doc.get('skins', [])], 'nodes': len(nodes),
           'meshes': len(doc.get('meshes', [])), 'animations': len(doc.get('animations', [])),
           'textures': len(doc.get('textures', [])), 'images': len(doc.get('images', [])),
           'materials': len(doc.get('materials', []))}
    attrs, wsum_err, max_inf = set(), 0.0, 0
    for m in doc['meshes']:
        for p in m['primitives']:
            a = p['attributes']
            if 'JOINTS_0' in a:
                attrs.add(tuple(sorted(k for k in a if k.startswith(('JOINTS', 'WEIGHTS')))))
                w = accessor(doc, binc, a['WEIGHTS_0']).astype(np.float64)
                wsum_err = max(wsum_err, float(np.abs(w.sum(axis=1) - 1).max()))
                max_inf = max(max_inf, int((w > 0).sum(axis=1).max()))
    rep['skin_attribute_sets'] = sorted(attrs)
    rep['max_influences'] = max_inf
    rep['weight_sum_max_error'] = wsum_err
    v7 = [n for n in names if 'Hip_Plate' in n or 'Hip_Motor' in n or n.startswith('Pelvis_') or n.endswith(
        ('_Fill', '_Hip_Liner'))]
    rep['v7_nodes'] = {n: names[parent[names.index(n)]] if names.index(n) in parent else None for n in sorted(v7)}
    plate_nodes = {i for i, n in enumerate(names) if n.startswith(('Hip_Plate_', 'Hip_Motor.'))}  # + v7.2 spin
    missing = []
    for an in doc.get('animations', []):
        targets = {ch['target']['node'] for ch in an['channels']}
        if not plate_nodes <= targets:
            missing.append(an.get('name'))
    rep['animations_without_plate_channels'] = missing
    rep['texture_sizes_note'] = 'image sizes: see the blend (glb images are embedded PNG/JPEG)'
    print(json.dumps(rep, indent=1))
    if len(sys.argv) > 2:
        json.dump(rep, open(sys.argv[2], 'w'), indent=1)


main()
