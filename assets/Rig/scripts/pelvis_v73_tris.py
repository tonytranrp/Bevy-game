"""Triangle census of the pelvis set, blend vs glb (round 4; budget gate D7 and the blend <-> export proof):

    blender -b Sentinel_Rig.blend --python pelvis_v73_tris.py -- blend OUT.json
    python -B pelvis_v73_tris.py glb Sentinel_Rig.glb BLEND.json OUT.json

`blend`: per visible mesh object: triangles, materials, parent bone / vertex groups, open (boundary) and
non-manifold edges, and whether it is NEW pelvis geometry (fills, skins, shells, caps, bezels, cups, ball, motor).
`glb`: per glb mesh (named after its node) the triangle count from the index accessors, compared with the blend
(mismatch list), plus the budget sums (new pelvis geometry <= 80,000, motor <= 20,000 per side, each fill <= 6,000).
"""

import json
import struct
import sys

NEW_SUFFIXES = ('_Fill', '_Skin', '_Hip_Cap', '_Hip_Ball', '_Hip_Motor_Bezel', '_Hip_Motor_Stator', '_Hip_Motor_Rotor',
                '_Window_Fill', '_Inner_Skin', '_Hip_Housing', '_Rim_Wall', '_Pouch_Mount')


def is_new(name):
    return name.endswith(NEW_SUFFIXES) or '_Hip_Motor_' in name


def blend(out):
    import bmesh
    import bpy
    res = {}
    for ob in bpy.context.scene.objects:
        if ob.type != 'MESH' or not ob.visible_get() or ob.hide_render or ob.name.startswith('_'):
            continue
        me = ob.data
        me.calc_loop_triangles()
        bm = bmesh.new()
        bm.from_mesh(me)
        open_e = sum(1 for e in bm.edges if e.is_boundary)
        nonman = sum(1 for e in bm.edges if not e.is_manifold and not e.is_boundary)
        bm.free()
        res[ob.name] = {
            'tris': len(me.loop_triangles), 'verts': len(me.vertices),
            'materials': [m.name if m else None for m in me.materials],
            'bone': ob.parent_bone if ob.parent_type == 'BONE' else [g.name for g in ob.vertex_groups],
            'open_edges': open_e, 'nonmanifold_edges': nonman, 'new': is_new(ob.name),
        }
    json.dump(res, open(out, 'w'), indent=1)
    new = {k: v['tris'] for k, v in res.items() if v['new']}
    print('TRIS blend objects', len(res), 'new pelvis', sum(new.values()))


def glb(path, ref, out):
    data = open(path, 'rb').read()
    jl = struct.unpack('<I', data[12:16])[0]
    doc = json.loads(data[20:20 + jl])
    mesh_tris = []
    for m in doc['meshes']:
        n = 0
        for p in m['primitives']:
            if 'indices' in p:
                n += doc['accessors'][p['indices']]['count'] // 3
            else:
                n += doc['accessors'][p['attributes']['POSITION']]['count'] // 3
        mesh_tris.append(n)
    by_node = {}
    for nd in doc['nodes']:
        if 'mesh' in nd:
            by_node[nd.get('name', '')] = mesh_tris[nd['mesh']]
    b = json.load(open(ref))
    mism = []
    for name, rec in b.items():
        if name not in by_node:
            mism.append((name, rec['tris'], None))
        elif by_node[name] != rec['tris']:
            mism.append((name, rec['tris'], by_node[name]))
    extra = sorted(set(by_node) - set(b))
    new = {k: v['tris'] for k, v in b.items() if v['new']}
    motor = {s: sum(v for k, v in new.items() if k.startswith(s) and '_Hip_Motor_' in k) for s in ('Left', 'Right')}
    fills = {k: v for k, v in new.items() if '_Hip_Motor_Stator' not in k and '_Hip_Motor_Rotor' not in k}
    rep = {'glb_meshes': len(by_node), 'blend_objects': len(b), 'mismatches': mism, 'glb_only': extra,
           'new_pelvis_tris': sum(new.values()), 'motor_tris_per_side': motor,
           'largest_fill': max(fills.items(), key=lambda kv: kv[1]) if fills else None,
           'fills_over_6000': {k: v for k, v in fills.items() if v > 6000}, 'new_objects': new,
           'glb_bytes': len(data)}
    json.dump(rep, open(out, 'w'), indent=1)
    print('TRIS glb meshes', len(by_node), 'mismatches', len(mism), 'glb-only', len(extra), 'new pelvis',
          rep['new_pelvis_tris'], 'motor', motor, 'largest fill', rep['largest_fill'])
    for m in mism[:20]:
        print('TRIS MISMATCH', m)


if __name__ == '__main__':
    if '--' in sys.argv:
        a = sys.argv[sys.argv.index('--') + 1:]
        blend(a[1])
    elif sys.argv[1] == 'glb':
        glb(sys.argv[2], sys.argv[3], sys.argv[4])
