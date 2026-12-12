"""v7 pelvis build, step 7: drop the 6 mm lips of the edge walls (headless Blender 5.3):

    blender -b IN.blend --python pelvis_nolip.py -- OUT.blend

The lips (wall bottom -> 6 mm toward the neighbour) followed the face-wise zigzag of the borders and showed as
saw teeth in the opened gaps (_inspection_pelvis/zoom). A lip face is a face of a *_Fill wall object none of whose
vertices lies on the open border of its piece (walls keep their UVs in the Meshy atlas; only faces are removed).
"""

import sys

import bmesh
import bpy

OUT = sys.argv[sys.argv.index('--') + 1]
PIECES = {'Left_Hip_Plate_Side_Fill': 'Left_Hip_Plate_Side', 'Left_Hip_Plate_Back_Fill': 'Left_Hip_Plate_Back',
          'Right_Hip_Plate_Side_Fill': 'Right_Hip_Plate_Side', 'Right_Hip_Plate_Back_Fill': 'Right_Hip_Plate_Back',
          'Pelvis_Belt_Fill': 'Pelvis_Belt', 'Pelvis_Centre_Fill': 'Pelvis_Centre',
          'Left_01_Hip_Fill': 'Left_01_Hip', 'Right_01_Hip_Fill': 'Right_01_Hip'}


def key(co):
    return (round(co.x * 1e5), round(co.y * 1e5), round(co.z * 1e5))


for fill_name, piece_name in PIECES.items():
    piece, fill = bpy.data.objects[piece_name], bpy.data.objects[fill_name]
    bm = bmesh.new()
    bm.from_mesh(piece.data)
    bm.transform(piece.matrix_world)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-7)
    border = {key(v.co) for e in bm.edges if e.is_boundary for v in e.verts}
    bm.free()
    fb = bmesh.new()
    fb.from_mesh(fill.data)
    mw = fill.matrix_world
    lips = [f for f in fb.faces if not any(key(mw @ v.co) in border for v in f.verts)]
    n0 = len(fb.faces)
    bmesh.ops.delete(fb, geom=lips, context='FACES')
    bmesh.ops.delete(fb, geom=[v for v in fb.verts if not v.link_faces], context='VERTS')
    fb.to_mesh(fill.data)
    fb.free()
    print('NOLIP', fill_name, n0, '->', len(fill.data.polygons))
bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
print('NOLIP SAVED', OUT)
