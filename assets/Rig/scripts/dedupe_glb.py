"""De-duplicates textures and materials of a glb in place (standard library only):

    python -I -B assets/Rig/scripts/dedupe_glb.py assets/Rig/export/Sentinel_Rig.glb

Blender's glTF exporter writes one texture entry per material slot even when they point at the same image and
sampler (Sentinel_Rig.glb: 153 textures over 9 images, 49 of 53 materials identical), and Bevy decodes and
uploads every texture entry separately (~2.3 GB VRAM, agent P's finding). This rewrites only the JSON chunk:
textures with the same (source, sampler, extensions) collapse to one, materials identical apart from their name
collapse to the first, and mesh primitives point at the survivors. The binary chunk is untouched.
"""

import json
import struct
import sys


def read(path):
    with open(path, 'rb') as f:
        data = f.read()
    magic, version, _ = struct.unpack('<III', data[:12])
    if magic != 0x46546C67 or version != 2:
        raise SystemExit(f'{path}: not a glTF 2 binary')
    json_len, json_type = struct.unpack('<II', data[12:20])
    if json_type != 0x4E4F534A:
        raise SystemExit(f'{path}: first chunk is not JSON')
    doc = json.loads(data[20:20 + json_len])
    rest = data[20 + json_len:]
    return doc, rest


def write(path, doc, rest):
    text = json.dumps(doc, separators=(',', ':')).encode('utf-8')
    text += b' ' * ((4 - len(text) % 4) % 4)
    total = 12 + 8 + len(text) + len(rest)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, total))
        f.write(struct.pack('<II', len(text), 0x4E4F534A))
        f.write(text)
        f.write(rest)


def remap_textures(node, mapping):
    """Rewrites every {"index": t} texture reference inside a material (any depth)."""
    if isinstance(node, dict):
        for key, value in node.items():
            if key.endswith('Texture') and isinstance(value, dict) and 'index' in value:
                value['index'] = mapping[value['index']]
            remap_textures(value, mapping)
    elif isinstance(node, list):
        for item in node:
            remap_textures(item, mapping)


def main():
    path = sys.argv[1]
    doc, rest = read(path)
    textures = doc.get('textures', [])
    keep_tex, tex_map, seen = [], {}, {}
    for i, tex in enumerate(textures):
        key = json.dumps({k: v for k, v in tex.items() if k != 'name'}, sort_keys=True)
        if key not in seen:
            seen[key] = len(keep_tex)
            keep_tex.append(tex)
        tex_map[i] = seen[key]
    materials = doc.get('materials', [])
    for mat in materials:
        remap_textures(mat, tex_map)
    keep_mat, mat_map, seen = [], {}, {}
    for i, mat in enumerate(materials):
        key = json.dumps({k: v for k, v in mat.items() if k != 'name'}, sort_keys=True)
        if key not in seen:
            seen[key] = len(keep_mat)
            keep_mat.append(mat)
        mat_map[i] = seen[key]
    for mesh in doc.get('meshes', []):
        for prim in mesh.get('primitives', []):
            if 'material' in prim:
                prim['material'] = mat_map[prim['material']]
    print(f'{path}: textures {len(textures)} -> {len(keep_tex)}, materials {len(materials)} -> {len(keep_mat)}')
    if keep_tex:
        doc['textures'] = keep_tex
    if keep_mat:
        doc['materials'] = keep_mat
    write(path, doc, rest)


if __name__ == '__main__':
    main()
