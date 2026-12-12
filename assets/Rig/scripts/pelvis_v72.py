"""v7.2 pelvis (COORD round 3, after the hybrid was rejected): on the v7.1 rig (headless Blender 5.3):

    blender -b Sentinel_Rig.blend --python pelvis_v72.py -- OUT.blend [--drop-skins] [--depth M]

(A) Motor drum always in its window: the window (cuff cut, bezel, cups) is on Hip_Rot, so the stator moves to
    Hip_Rot too; the rotor goes on a new bone Hip_Motor.<s> (child of Hip_Rot, head on the drum axis, local Y = the
    rest flex axis) that counter-spins by k_spin x flex pose angle (k_spin = -1: the hub keeps the v7.1 motion
    relative to the drum). Rotor and stator are coaxial at every pose, so the drum can never leave the window.
(B) No black fills: every object with material Pelvis_Fill (ball, socket, cuff caps, walls, skins, cups, bezel)
    takes the ARMOUR material and maps. Walls / skins / cups / bezel: the material and UVs of the armour they sit
    under (Material.050 / Body_Armour_Torso on the torso pieces, Material.001 on the cuff and thigh); corner UVs =
    the armour UV at the corner's nearest armour point (continuous inside each atlas island; faces across an
    island seam take the affine map of the triangle under their centre). Round inner parts (ball, socket, cuff
    caps): the cuff's Material.001 with mirrored tiles of the largest plain square of its biggest UV island, laid
    on a sphere about the hip pivot at the armour's texel density (continuous, no atlas mosaic). Sources: Body_Torso, Pelvis_Belt, Pelvis_Centre, <S>_Hip_Plate_Side / Back, <S>_01_Hip,
    <S>_02_Thigh. Pelvis_Fill and its Meshy maps are removed. (Tried first and dropped: per-face UVs only (a
    mosaic of atlas islands on the deep ball) and a Cycles bake of the armour into the fill atlas (colour alone has
    too little detail: a flat dark ball; baked normals came out speckled).)
(D) Budget (brief 4.3: new pelvis geometry <= 80k triangles, motor <= 20k per side, each fill <= 6k):
    - The hip sockets are deleted: closed spheres inside the hip balls, never visible.
    - The balls are decimated to 1,900 triangles.
    - Each stator loses the faces no ray can leave past the Hip_Rot-rigid parts (lossless: they share its bone), then
      is welded (0.1 mm) and decimated to STATOR_TRIS (UV seams kept, sharp edges by angle).
    - The plate skins and inner shells are NOT decimated: every collapse of them tripled the see-through.
(C) --drop-skins deletes the plate skins (<S>_Hip_Plate_*_Skin: the torn fragments of round 3);
    --depth M pushes every remaining non-wall fill vertex that is closer than M (default 0 = off) to the outer
    armour back along the inward normal of the nearest armour face, so it sits at least M behind the surface.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform, intersect_line_plane

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pelvis_common as pc  # noqa: E402

ARGS = sys.argv[sys.argv.index('--') + 1:] if __name__ == '__main__' else []  # importable (round 4: pelvis_v73 uses it)
OUT = ARGS[0] if ARGS else None
DROP_SKINS = '--drop-skins' in ARGS
DEPTH = float(ARGS[ARGS.index('--depth') + 1]) if '--depth' in ARGS else 0.0
K_SPIN = -1.0
BUDGET = {'_Hip_Ball': 1900}  # skins / shells are NOT decimated: every collapse of them tripled the see-through
STATOR_TRIS = 4700  # per side; with the rotor (875) 5,575 per side
RIGID_CUFF = ['<S>_01_Hip', '<S>_02_Thigh', '<S>_01_Hip_Window_Fill', '<S>_02_Thigh_Window_Fill', '<S>_Hip_Motor_Bezel',
              '<S>_01_Hip_Fill', '<S>_01_Hip_Cap', '<S>_Hip_Ball', '<S>_Thigh_Strap', '<S>_Hip_Motor_Stator']
COVER = {'_Hip_Plate_Side_Skin': ['<S>_Hip_Plate_Side'], '_Hip_Plate_Back_Skin': ['<S>_Hip_Plate_Back'],
         'Pelvis_Belt_Inner_Skin': ['Pelvis_Belt'], 'Pelvis_Centre_Inner_Skin': ['Pelvis_Centre']}
THIN = 0.005  # skin vertices closer than this to their plate are not decimated
SEAM = 4.0  # UV edge / (texel density x 3D edge) above this = the corners sit on different atlas islands
RADIAL = ('_Hip_Ball', '_Hip_Socket', '_01_Hip_Cap')
SIDES = (('L', 'Left'), ('R', 'Right'))


def motor(arm):
    axes = {s: pc.hip_axes_world(s, arm) for s, _ in SIDES}
    keep = {}
    for s, side in SIDES:
        for part in ('Stator', 'Rotor'):
            ob = bpy.data.objects[f'{side}_Hip_Motor_{part}']
            keep[ob.name] = ob.matrix_world.copy()
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode='EDIT')
    eb = arm.data.edit_bones
    inv = arm.matrix_world.inverted()
    for s, side in SIDES:
        ax, pivot = axes[s]
        a = ax['Hip_Flex']
        rotor = bpy.data.objects[f'{side}_Hip_Motor_Rotor']
        cx = sum((rotor.matrix_world @ Vector(c)).x for c in rotor.bound_box) / 8.0
        head = pivot + a * ((cx - pivot.x) / a.x)
        name = f'Hip_Motor.{s}'
        b = eb.get(name) or eb.new(name)
        b.head = inv @ head
        b.tail = inv @ (head + a * 0.04)
        b.roll = 0.0
        b.parent = eb[f'Hip_Rot.{s}']
        b.use_connect = False
        b.use_deform = True
    bpy.ops.object.mode_set(mode='OBJECT')
    for s, side in SIDES:
        bb = arm.data.bones[f'Hip_Motor.{s}']
        bb['spin_of'] = f'Hip_Flex.{s}'
        bb['k_spin'] = K_SPIN
        arm.pose.bones[bb.name].rotation_mode = 'QUATERNION'
        for part, bone in (('Stator', f'Hip_Rot.{s}'), ('Rotor', f'Hip_Motor.{s}')):
            ob = bpy.data.objects[f'{side}_Hip_Motor_{part}']
            ob.parent = arm
            ob.parent_type = 'BONE'
            ob.parent_bone = bone
            bpy.context.view_layer.update()
            ob.matrix_world = keep[ob.name]
    bpy.context.view_layer.update()
    for n, m in keep.items():
        d = (bpy.data.objects[n].matrix_world.translation - m.translation).length
        print('V72 motor', n, '->', bpy.data.objects[n].parent_bone, 'moved', f'{d:.2e}')


class Source:
    """Rest-pose world triangles of one armour object with UVs, materials and its median texel density."""

    def __init__(self, ob):
        self.ob = ob
        me = ob.data
        me.calc_loop_triangles()
        mw = ob.matrix_world
        uv = me.uv_layers.active.data
        self.verts = [mw @ v.co for v in me.vertices]
        self.tris = [tuple(t.vertices) for t in me.loop_triangles]
        self.uvs = [tuple(Vector((*uv[li].uv, 0.0)) for li in t.loops) for t in me.loop_triangles]
        self.mats = [ob.material_slots[t.material_index].material if ob.material_slots else None
                     for t in me.loop_triangles]
        self.bvh = BVHTree.FromPolygons(self.verts, self.tris)
        dens = []
        for (a, b, c), (ua, ub, uc) in zip(self.tris[::7], self.uvs[::7]):
            A = (self.verts[b] - self.verts[a]).cross(self.verts[c] - self.verts[a]).length
            U = (ub - ua).cross(uc - ua).length
            if A > 1e-12 and U > 0:
                dens.append(math.sqrt(U / A))
        dens.sort()
        self.density = dens[len(dens) // 2] if dens else 1.0  # UV units per metre

    def tri(self, i):
        return [self.verts[j] for j in self.tris[i]]

    def uv_at(self, i, q):
        a, b, c = self.tri(i)
        ua, ub, uc = self.uvs[i]
        return barycentric_transform(q, a, b, c, ua, ub, uc)


def sources_for(name):
    side = 'Left' if name.startswith('Left_') else 'Right' if name.startswith('Right_') else None
    names = ['Body_Torso', 'Pelvis_Belt', 'Pelvis_Centre']
    sides = [side] if side else ['Left', 'Right']
    for sd in sides:
        names += [f'{sd}_Hip_Plate_Side', f'{sd}_Hip_Plate_Back', f'{sd}_01_Hip', f'{sd}_02_Thigh']
    return names


def project(srcs, p, radial, pivot):
    """Armour point a fill point sits under: (source, triangle, hit point) by a ray from the pivot through P
    (radial) or the nearest point."""
    best = None
    if radial:
        d = p - pivot
        if d.length > 1e-6:
            d.normalize()
            for src in srcs:
                hit = src.bvh.ray_cast(pivot, d)
                if hit[0] is not None and (best is None or hit[3] < best[3]):
                    best = (src, hit[2], hit[0], hit[3])
    if best is None:
        for src in srcs:
            hit = src.bvh.find_nearest(p)
            if hit[0] is not None and (best is None or hit[3] < best[3]):
                best = (src, hit[2], hit[0], hit[3])
    return best


def plain_patch(ob):
    """Largest square of plain armour texture inside the largest UV island of OB (a cuff): (min corner, side,
    material, texel density). Coverage = 9 x 9 probe points all inside island triangles."""
    from bpy_extras.bmesh_utils import bmesh_linked_uv_islands
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    uvl = bm.loops.layers.uv.active
    best = None
    for isl in bmesh_linked_uv_islands(bm, uvl):
        area, cen, tris = 0.0, Vector((0.0, 0.0)), []
        for f in isl:
            uv = [l[uvl].uv.copy() for l in f.loops]
            for k in range(1, len(uv) - 1):
                a, b, c = uv[0], uv[k], uv[k + 1]
                ar = abs((b - a).cross(c - a)) / 2.0
                area += ar
                cen += (a + b + c) / 3.0 * ar
                tris.append((a, b, c))
        if best is None or area > best[0]:
            best = (area, cen / max(area, 1e-12), tris)
    bm.free()
    area, cen, tris = best
    verts, polys = [], []
    for a, b, c in tris:
        polys.append((len(verts), len(verts) + 1, len(verts) + 2))
        verts += [Vector((a.x, a.y, 0.0)), Vector((b.x, b.y, 0.0)), Vector((c.x, c.y, 0.0))]
    tree = BVHTree.FromPolygons(verts, polys)

    def inside(u, v):
        return tree.ray_cast(Vector((u, v, 1.0)), Vector((0.0, 0.0, -1.0)))[0] is not None
    side = 0.8 * math.sqrt(area)
    while side > 1e-3:
        lo = cen - Vector((side / 2, side / 2))
        if all(inside(lo.x + side * i / 8, lo.y + side * j / 8) for i in range(9) for j in range(9)):
            break
        side *= 0.85
    return lo, side, ob.material_slots[0].material, Source(ob).density


def tri_wave(x):
    """0..1..0 mirrored repeat (continuous): tiles a texture patch with no seam."""
    x = x % 2.0
    return x if x <= 1.0 else 2.0 - x


def patch_uvs(ob, pivot, axis, patch):
    """Ball / socket / cap corners -> mirrored tiles of PATCH: arc-length coordinates on a sphere about the hip
    pivot (pole = the flex axis, azimuth seam pointing down into the thigh), scaled by the armour texel density."""
    lo, side, _, dens = patch
    up = Vector((0.0, 0.0, 1.0))
    e1 = (up - axis * up.dot(axis)).normalized()
    e2 = axis.cross(e1)
    mw = ob.matrix_world
    out = []
    for v in ob.data.vertices:
        d = mw @ v.co - pivot
        r = max(d.length, 1e-6)
        theta = math.acos(max(-1.0, min(1.0, d.dot(axis) / r)))
        phi = math.atan2(d.dot(e2), d.dot(e1))
        out.append(Vector((lo.x + side * tri_wave(r * phi * dens / side), lo.y + side * tri_wave(r * theta * dens / side))))
    return out


def retexture(arm, fills):
    """Each fill shows the armour it sits under, with the ARMOUR's own material and maps: corner UVs = the
    armour UV at the corner's projection (continuous inside an atlas island); a face whose corners land on
    different islands / materials (UV edge > SEAM x the source's texel density x its 3D edge) takes the affine
    UV map of the triangle under its centre instead (a thin panel seam, no smeared atlas)."""
    cache = {}
    for ob in fills:
        srcs = []
        for n in sources_for(ob.name):
            if n not in cache and n in bpy.data.objects:
                cache[n] = Source(bpy.data.objects[n])
            if n in cache:
                srcs.append(cache[n])
        radial = ob.name.endswith(RADIAL)
        s1 = 'L' if ob.name.startswith('Left_') else 'R'
        axes, pivot = pc.hip_axes_world(s1, arm)
        me = ob.data
        if me.users > 1:
            ob.data = me = me.copy()
        mw = ob.matrix_world
        if radial:
            key = f'patch_{s1}'
            if key not in cache:
                cache[key] = plain_patch(bpy.data.objects[f"{'Left' if s1 == 'L' else 'Right'}_01_Hip"])
                lo, side, m, dens = cache[key]
                print('V72 patch', s1, 'uv', tuple(round(x, 4) for x in lo), 'side', round(side, 4), m.name,
                      'density', round(dens, 3), flush=True)
            patch = cache[key]
            uvs = patch_uvs(ob, pivot, axes['Hip_Flex'], patch)
            me.materials.clear()
            me.materials.append(patch[2])
            while len(me.uv_layers):
                me.uv_layers.remove(me.uv_layers[0])
            uvl = me.uv_layers.new(name='UVMap')
            for poly in me.polygons:
                poly.material_index = 0
                for li in poly.loop_indices:
                    uv = uvs[me.loops[li].vertex_index]
                    uvl.data[li].uv = (uv.x, uv.y)
            print('V72 retex', ob.name, len(me.polygons), 'faces, plain armour patch tiles', flush=True)
            continue
        wv = [mw @ v.co for v in me.vertices]
        vhit = [project(srcs, p, radial, pivot) for p in wv]
        faces = []
        nseam = 0
        for poly in me.polygons:
            hs = [vhit[i] for i in poly.vertices]
            ok = all(h is not None for h in hs) and len({(h[0].ob.name, h[0].mats[h[1]]) for h in hs}) == 1
            if ok:
                src = hs[0][0]
                uvs = [src.uv_at(h[1], h[2]) for h in hs]
                n = len(hs)
                for k in range(n):
                    duv = (uvs[k] - uvs[(k + 1) % n]).length
                    dx = (hs[k][2] - hs[(k + 1) % n][2]).length
                    if duv > SEAM * src.density * max(dx, 1e-4):
                        ok = False
                        break
            if ok:
                faces.append((src, src.mats[hs[0][1]], uvs))
                continue
            nseam += 1
            c = sum((wv[i] for i in poly.vertices), Vector()) / len(poly.vertices)
            h = project(srcs, c, radial, pivot)
            src, ti = h[0], h[1]
            a, b, c3 = src.tri(ti)
            nrm = (b - a).cross(c3 - a)
            uvs = []
            for i in poly.vertices:
                q = wv[i]
                if radial:
                    q2 = intersect_line_plane(pivot, wv[i], a, nrm)
                    q = q2 if q2 is not None else q
                uvs.append(src.uv_at(ti, q))
            faces.append((src, src.mats[ti], uvs))
        mats = []
        for _, m, _ in faces:
            if m not in mats:
                mats.append(m)
        me.materials.clear()
        for m in mats:
            me.materials.append(m)
        while len(me.uv_layers):
            me.uv_layers.remove(me.uv_layers[0])
        uvl = me.uv_layers.new(name='UVMap')
        for poly, (_, m, uvs) in zip(me.polygons, faces):
            poly.material_index = mats.index(m)
            for li, uv in zip(poly.loop_indices, uvs):
                uvl.data[li].uv = (uv.x, uv.y)
        print('V72 retex', ob.name, len(me.polygons), 'faces', nseam, 'seam faces', [m.name for m in mats], flush=True)


def push_depth(fills):
    """Every fill vertex closer than DEPTH to the rest armour (all sources) moves inward to DEPTH."""
    srcs = [Source(bpy.data.objects[n]) for n in sources_for('') if n in bpy.data.objects]
    for ob in fills:
        if ob.name.endswith(('_Fill',)):  # walls connect to the cut rim: they must start at the surface
            continue
        me = ob.data
        mw = ob.matrix_world
        imw = mw.inverted()
        moved = 0
        for v in me.vertices:
            w = mw @ v.co
            best = None
            for src in srcs:
                hit = src.bvh.find_nearest(w)
                if hit[0] is not None and (best is None or hit[3] < best[3]):
                    best = hit
            if best is None or best[3] >= DEPTH:
                continue
            n = best[1].normalized()  # armour faces point outward
            v.co = imw @ (best[0] - n * DEPTH)
            moved += 1
        print('V72 depth', ob.name, 'moved', moved, 'of', len(me.vertices))


def tri_count(ob):
    return sum(len(p.vertices) - 2 for p in ob.data.polygons)


def fib_dirs(n):
    out = []
    ga = math.pi * (3.0 - math.sqrt(5.0))
    for i in range(n):
        z = 1.0 - 2.0 * (i + 0.5) / n
        r = math.sqrt(max(0.0, 1.0 - z * z))
        out.append(Vector((r * math.cos(ga * i), r * math.sin(ga * i), z)))
    return out


def cull_hidden_stator(s, side):
    """The stator rides on Hip_Rot with the cuff, thigh, window cups, bezel, cuff cap and hip ball: their mutual
    occlusion never changes with the pose. A stator face from which no ray (96 directions over the WHOLE sphere,
    from both sides of the face: the materials are double-sided) reaches beyond 1 m without hitting one of them is
    never visible: deleted. Lossless for every pose."""
    st = bpy.data.objects.get(f'{side}_Hip_Motor_Stator')
    if st is None:
        return
    occ = [bpy.data.objects.get(n.replace('<S>', side)) for n in RIGID_CUFF]
    occ = [o for o in occ if o is not None]
    verts, polys = [], []
    for o in occ:
        mw = o.matrix_world
        off = len(verts)
        verts += [mw @ v.co for v in o.data.vertices]
        polys += [tuple(i + off for i in pl.vertices) for pl in o.data.polygons]
    tree = BVHTree.FromPolygons(verts, polys)
    dirs = fib_dirs(96)
    mw = st.matrix_world
    nm = mw.to_3x3().inverted().transposed()
    hidden = []
    for pl in st.data.polygons:
        c = mw @ pl.center
        n = (nm @ pl.normal).normalized()
        seen = False
        for d in dirs:
            o = c + (n if d.dot(n) >= 0 else -n) * 2e-5
            if tree.ray_cast(o, d, 1.0)[0] is None:
                seen = True
                break
        if not seen:
            hidden.append(pl.index)
    bm = bmesh.new()
    bm.from_mesh(st.data)
    bm.faces.ensure_lookup_table()
    n0 = len(bm.faces)
    bmesh.ops.delete(bm, geom=[bm.faces[i] for i in hidden], context='FACES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(st.data)
    bm.free()
    print(f'V72 budget {st.name}: {len(hidden)} of {n0} faces never visible (inside the cuff / cups), deleted', flush=True)
    # the rest: weld the decimated Meshy soup (0.1 mm), collapse to STATOR_TRIS without crossing UV seams, then
    # hard-surface normals (smooth, sharp above 30 deg) instead of the soup's custom normals
    bm = bmesh.new()
    bm.from_mesh(st.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bm.to_mesh(st.data)
    bm.free()
    n1 = tri_count(st)
    mod = st.modifiers.new('_decimate', 'DECIMATE')
    mod.decimate_type = 'COLLAPSE'
    mod.ratio = min(1.0, STATOR_TRIS / max(n1, 1))
    mod.delimit = {'UV'}
    mod.use_collapse_triangulate = True
    dg = bpy.context.evaluated_depsgraph_get()
    dg.update()
    new = bpy.data.meshes.new_from_object(st.evaluated_get(dg))
    old = st.data
    st.modifiers.remove(mod)
    st.data = new
    new.name = old.name
    if old.users == 0:
        bpy.data.meshes.remove(old)
    bpy.ops.object.select_all(action='DESELECT')
    st.select_set(True)
    bpy.context.view_layer.objects.active = st
    if st.data.has_custom_normals:
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    st.data.shade_smooth()
    st.data.set_sharp_from_angle(angle=math.radians(30.0))
    print(f'V72 budget {st.name}: welded {n1} -> decimated {tri_count(st)} tris (UV seams kept, sharp > 30 deg)',
          flush=True)


def budget(fills):
    """Brief 4.3: all new pelvis geometry <= 80k triangles, each fill <= 6k. The hip socket (Pelvis) is a closed
    sphere concentric with the hip ball (Hip_Rot) and smaller, so it is inside the ball at every pose: deleted.
    Balls and inner skins are decimated (Blender collapse) to BUDGET; open skins keep their border vertices
    (only interior vertices are in the decimation group)."""
    for s, side in SIDES:
        ball, sock = bpy.data.objects.get(f'{side}_Hip_Ball'), bpy.data.objects.get(f'{side}_Hip_Socket')
        if ball is None or sock is None:
            continue

        def centre_radius(o):
            pts = [o.matrix_world @ v.co for v in o.data.vertices]
            c = sum(pts, Vector()) / len(pts)
            return c, sum((p - c).length for p in pts) / len(pts)
        cb, rb = centre_radius(ball)
        cs, rs = centre_radius(sock)
        if (cb - cs).length < 1e-3 and rs < rb:
            fills.remove(sock)
            bpy.data.objects.remove(sock, do_unlink=True)
            print(f'V72 budget deleted {side}_Hip_Socket (r {rs * 1000:.1f} mm inside ball r {rb * 1000:.1f} mm, '
                  f'centres {(cb - cs).length * 1000:.2f} mm apart)')
    dg = bpy.context.evaluated_depsgraph_get()
    for ob in fills:
        target = next((t for suf, t in BUDGET.items() if ob.name.endswith(suf)), None)
        n0 = tri_count(ob)
        if target is None or n0 <= target:
            continue
        if ob.data.users > 1:
            ob.data = ob.data.copy()
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        border = {v.index for v in bm.verts if any(e.is_boundary for e in v.link_edges)}
        bm.free()
        keep = set(border)
        cover = COVER.get(next((suf for suf in COVER if ob.name.endswith(suf)), ''), None)
        if cover:  # vertices closer than THIN to the armour above them stay: a collapse there would poke through
            side = 'Left' if ob.name.startswith('Left_') else 'Right'
            cov = [bpy.data.objects[c.replace('<S>', side)] for c in cover]
            trees = []
            for c in cov:
                cv = [c.matrix_world @ v.co for v in c.data.vertices]
                trees.append(BVHTree.FromPolygons(cv, [tuple(pl.vertices) for pl in c.data.polygons]))
            mw = ob.matrix_world
            for v in ob.data.vertices:
                w = mw @ v.co
                d = min((t.find_nearest(w)[3] for t in trees), default=1.0)
                if d is not None and d < THIN:
                    keep.add(v.index)
        g = ob.vertex_groups.new(name='_decimate')
        g.add([v.index for v in ob.data.vertices if v.index not in keep], 1.0, 'REPLACE')
        mod = ob.modifiers.new('_decimate', 'DECIMATE')
        mod.decimate_type = 'COLLAPSE'
        mod.ratio = target / n0
        mod.vertex_group = g.name
        mod.use_collapse_triangulate = True
        dg.update()
        new = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
        old = ob.data
        ob.modifiers.remove(mod)
        ob.data = new
        new.name = old.name
        if old.users == 0:
            bpy.data.meshes.remove(old)
        ob.vertex_groups.remove(ob.vertex_groups['_decimate'])
        dg = bpy.context.evaluated_depsgraph_get()
        print('V72 budget', ob.name, n0, '->', tri_count(ob), 'tris,', len(keep), 'vertices kept (border / thin)',
              flush=True)
    for s, side in SIDES:  # after the ball decimation: the culling sees the final ball
        cull_hidden_stator(s, side)


def main():
    arm = pc.rig()
    pc.clear_pose(arm)
    bpy.context.view_layer.update()
    motor(arm)
    if DROP_SKINS:
        for s, side in SIDES:
            for kind in ('Side', 'Back'):
                ob = bpy.data.objects.get(f'{side}_Hip_Plate_{kind}_Skin')
                if ob:
                    bpy.data.objects.remove(ob, do_unlink=True)
                    print('V72 dropped', f'{side}_Hip_Plate_{kind}_Skin')
    fill_mat = bpy.data.materials.get('Pelvis_Fill')
    fills = [o for o in bpy.data.objects if o.type == 'MESH' and 'BACKUP' not in o.name
             and any(m == fill_mat for m in o.data.materials)]
    budget(fills)
    if DEPTH > 0:
        push_depth(fills)
    retexture(arm, fills)
    motors = [o for o in bpy.data.objects if o.type == 'MESH' and '_Hip_Motor_' in o.name and 'BACKUP' not in o.name]
    print('V72 budget new pelvis geometry: fills', sum(tri_count(o) for o in fills), '+ motors / bezels',
          sum(tri_count(o) for o in motors if o not in fills), 'tris (gate 80,000)')
    if fill_mat and fill_mat.users == 0:
        imgs = [n.image for n in fill_mat.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image]
        bpy.data.materials.remove(fill_mat)
        for im in imgs:
            if im.users == 0:
                bpy.data.images.remove(im)
        print('V72 removed Pelvis_Fill and', len(imgs), 'images')
    bpy.ops.wm.save_as_mainfile(filepath=OUT, compress=True)
    print('V72 SAVED', OUT)


if __name__ == '__main__':
    main()
