"""Authors the Sentinel's locomotion cycles (`Loco_Walk`, `Loco_Run`, `Loco_Sprint`) in `Sentinel_Rig.blend`.

Run headless from the repository root (Blender 5.3):

    blender -b assets/Rig/Sentinel_Rig.blend --python assets/Rig/scripts/author_cycles.py -- [--save] [--report FILE]

Numbers: `Design/Research/01_human_locomotion.md` (s2.2 strides and cycle times, s3 joint curves, s3.4 pelvis and
trunk, s4 arm swing, s10 heavy-robot deltas, s12.1 the clip table) with the COORD speeds 1.5 / 4.0 / 6.5 m/s.

How a cycle is built (per frame, both legs; left contact at phase 0, right at 0.5):
- stance: the foot is planted and slides backward under the body at exactly the clip's speed (so the game, which
  plays the cycle at speed / stride, shows no foot sliding at the authored speed); the sole is flat, then rolls
  about its front edge (heel rise) up to toe-off; the sprint lands on the forefoot. The leg reaches it by IK
  (hip flexion + abduction, knee, ankle flexion; numerical least squares on our own forward kinematics of the
  bone chain). The pelvis (Root) height is solved from the stance leg with the research's stance knee curve, the
  lower of two stance legs wins, then smoothed over the loop;
- swing: the research's joint curve plus a linear correction that joins the IK poses at toe-off and contact;
- flight (both feet off the ground, runs only): the Root follows a ballistic arc between take-off and landing;
- trunk: the Root is pitched forward by the gait's lean (it carries pelvis, torso, head and arms);
- arms: contralateral swing of the shoulder pitch and the elbow about the research's means; the wrist and
  fingers hold the relaxed hand pose (copied from `L3_Pose_Relaxed` / `R3_Pose_Relaxed`);
- driven bones (hip / ankle helpers, knee link, shoulder tuck scale and plates) are keyed with their evaluated
  values on every frame, like the existing cycles (glTF and Bevy play no drivers).

Every frame is keyed (24 fps, LINEAR), frame 1 = key 0, the last key repeats the first. The report lists per clip:
the stance foot's backward speed (must equal the clip speed), the deepest sole point (must be >= 0 = no sinking
below the rest ground), the swing clearance and the pelvis bob.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
BLEND_DIR = os.path.dirname(bpy.data.filepath)
FPS = 24
G = 9.81
ARM = bpy.data.objects['Sentinel_Rig']
SIDES = ('L', 'R')
LEG = ['Hip_Flex', 'Hip_Abd', 'Hip_Rot', 'Knee', 'Ankle_Flex', 'Ankle_Inv']
AXIS_INDEX = {'X': 0, 'Y': 1, 'Z': 2}


def lerp(a, b, t):
    return a + (b - a) * t


def smoothstep(e0, e1, x):
    t = min(max((x - e0) / (e1 - e0), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def periodic_curve(points):
    """Catmull-Rom through (phase 0..1, value) points, periodic (the curve wraps from the last point to the first)."""
    pts = sorted(points)
    n = len(pts)
    xs = [pts[i % n][0] + math.floor(i / n) for i in range(-1, n + 2)]
    ys = [pts[i % n][1] for i in range(-1, n + 2)]

    def at(p):
        p %= 1.0
        if p < xs[1]:
            p += 1.0
        for i in range(1, n + 1):
            if xs[i] <= p <= xs[i + 1]:
                x0, x1, x2, x3 = xs[i - 1], xs[i], xs[i + 1], xs[i + 2]
                y0, y1, y2, y3 = ys[i - 1], ys[i], ys[i + 1], ys[i + 2]
                t = (p - x1) / (x2 - x1)
                m1 = (y2 - y0) / (x2 - x0) * (x2 - x1)
                m2 = (y3 - y1) / (x3 - x1) * (x2 - x1)
                t2, t3 = t * t, t * t * t
                return (2 * t3 - 3 * t2 + 1) * y1 + (t3 - 2 * t2 + t) * m1 + (-2 * t3 + 3 * t2) * y2 + (t3 - t2) * m2
        return ys[1]

    return at


def table(row):
    """A research table row at 0, 10, ..., 100 % of the cycle -> periodic curve (100 % = 0 %)."""
    return periodic_curve([(i / 10.0, v) for i, v in enumerate(row[:10])])


# ----------------------------------------------------------------------------------------------- gait specs
# Joint curves: anatomical degrees over the cycle from the foot's own contact (s3.1 walk 1.3 m/s, s3.2 run
# 3.2 m/s, s3.3 sprint events). Stance knee: the research value (heavy deltas s10 for the run: stance knee peak
# 50-55, duty 40-42 %). Only the swing part of hip / knee / ankle is used from the tables (stance comes from IK).
GAITS = {
    'Loco_Walk': dict(
        speed=1.5, keys=23, duty=0.58, lean_deg=2.0,
        hip=table([30, 27, 18, 8, -2, -10, -2, 18, 30, 33]),
        knee=table([5, 17, 13, 6, 4, 10, 36, 60, 45, 15]),
        ankle=table([0, -7, 3, 6, 9, 8, -15, -10, -2, 0]),
        stance_knee=periodic_curve([(0.0, 5), (0.12, 17), (0.4, 5), (0.61, 36), (0.8, 30)]),
        contact_ahead=0.33, heel_rise=(0.55, 1.0), toe_off_pitch=40.0, forefoot=0.0, clearance_m=0.02,
        hip_abd=2.0,
        shoulder=(4.0, 17.0), elbow=(32.0, 17.0),
    ),
    'Loco_Run': dict(
        speed=4.0, keys=17, duty=0.33, lean_deg=8.0,
        hip=table([45, 38, 25, 10, -8, -5, 15, 38, 53, 52]),
        knee=table([25, 38, 44, 34, 25, 45, 75, 90, 80, 45]),
        ankle=table([10, 24, 25, 5, -17, -18, -5, 8, 10, 8]),
        stance_knee=periodic_curve([(0.0, 25), (0.18, 52), (0.41, 28), (0.7, 90), (0.85, 70)]),
        contact_ahead=0.33, heel_rise=(0.4, 1.0), toe_off_pitch=35.0, forefoot=0.0, clearance_m=0.04,
        hip_abd=1.0,
        shoulder=(6.0, 30.0), elbow=(90.0, 12.0),
    ),
    'Loco_Sprint': dict(
        speed=6.5, keys=13, duty=0.24, lean_deg=10.0,
        hip=periodic_curve([(0.0, 47), (0.09, 35), (0.27, -12), (0.45, 15), (0.62, 45), (0.78, 70), (0.93, 50)]),
        knee=periodic_curve([(0.0, 28), (0.09, 38), (0.27, 22), (0.45, 80), (0.62, 115), (0.78, 80), (0.93, 35)]),
        ankle=periodic_curve([(0.0, -3), (0.09, 15), (0.27, -27), (0.45, -10), (0.62, -5), (0.78, 0), (0.93, 0)]),
        stance_knee=periodic_curve([(0.0, 28), (0.1, 40), (0.3, 22), (0.62, 115), (0.8, 80)]),
        contact_ahead=0.25, heel_rise=(0.3, 1.0), toe_off_pitch=40.0, forefoot=8.0, clearance_m=0.05,
        hip_abd=0.5,
        shoulder=(8.0, 42.0), elbow=(88.0, 12.0),
    ),
}


# ----------------------------------------------------------------------------------------------- rig data
def load_json(name):
    with open(os.path.join(BLEND_DIR, name), encoding='utf-8') as f:
        return json.load(f)


LEG_JSON = {s: load_json(f'leg_{"left" if s == "L" else "right"}_joints.json') for s in SIDES}
ARM_JSON = {s: load_json(f'arm_{"left" if s == "L" else "right"}_joints.json') for s in SIDES}


def joint_info(side, key):
    """(bone name, euler index, anat sign) of a leg main joint."""
    name = f'{key}.{side}'
    for b in LEG_JSON[side]['bones']:
        if b['name'] == name:
            return name, AXIS_INDEX[b['rig_axis']], float(b['anat_sign'])
    raise KeyError(name)


def arm_info(side, key):
    name = f'{key}.{side}'
    for b in ARM_JSON[side]['bones']:
        if b['name'] == name:
            return name, AXIS_INDEX[b['rig_axis']], float(b['anat_sign'])
    raise KeyError(name)


BONES = ARM.data.bones
POSE = ARM.pose.bones


def rest_local(name):
    """A bone's rest matrix relative to its parent (armature space)."""
    bone = BONES[name]
    if bone.parent is None:
        return bone.matrix_local.copy()
    return bone.parent.matrix_local.inverted() @ bone.matrix_local


REST_LOCAL = {}


def leg_chain(side):
    return [joint_info(side, k) for k in LEG]


def euler_matrix(index, angle):
    return Matrix.Rotation(angle, 4, 'XYZ'[index])


def root_matrix(height, lean_rad):
    """Root's pose basis: lean about its local X, lift along its local Y (= world up)."""
    return Matrix.Translation(Vector((0.0, height, 0.0))) @ Quaternion(Vector((1, 0, 0)), lean_rad).to_matrix().to_4x4()


def fk(side, anat, height, lean_rad):
    """Armature-space matrices of the leg chain for anatomical angles (deg) {key: value}."""
    m_root = BONES['Root'].matrix_local @ root_matrix(height, lean_rad)
    m = m_root @ REST_LOCAL['Pelvis']
    out = {}
    for (name, index, sign), key in zip(leg_chain(side), LEG):
        m = m @ REST_LOCAL[name] @ euler_matrix(index, math.radians(anat.get(key, 0.0) * sign))
        out[key] = m
    return out


# Sole points: the lowest vertices of each foot (within 4 mm of the rest sole), in Ankle_Inv's rest frame.
SOLE = {}
ANKLE_REST = {}


def collect_soles():
    deps = bpy.context.evaluated_depsgraph_get()
    for side, prefix in zip(SIDES, ('Left', 'Right')):
        pts = []
        for part in ('06_Foot', '07_Heel'):
            obj = bpy.data.objects.get(f'{prefix}_{part}')
            if obj is None:
                continue
            ev = obj.evaluated_get(deps)
            mesh = ev.to_mesh()
            mw = ev.matrix_world
            pts.extend(mw @ v.co for v in mesh.vertices)
            ev.to_mesh_clear()
        floor = min(p.z for p in pts)
        low = [p for p in pts if p.z < floor + 0.004]
        inv = BONES[f'Ankle_Inv.{side}'].matrix_local.inverted()
        SOLE[side] = [inv @ p for p in low]
        ANKLE_REST[side] = BONES[f'Ankle_Inv.{side}'].matrix_local.translation.copy()
    return floor


def sole_world(side, m_ankle):
    return [m_ankle @ p for p in SOLE[side]]


TOES = ('Toe_Inner_01', 'Toe_Middle_01', 'Toe_Outer_01')


def toe_edge(side, sole_z):
    """The heel-rise pivot: the ground point under the toe base joints (MTP; armature space, rest). The claws stay
    flat on the ground while the foot rolls about it (the toe base joints extend by the roll angle)."""
    heads = [BONES[f'{t}.{side}'].head_local for t in TOES]
    c = sum(heads, Vector()) / len(heads)
    return Vector((c.x, c.y, sole_z))


# ----------------------------------------------------------------------------------------------- IK
# Bounds the IK keeps (anatomical degrees): the JSON human ranges, the hip extension widened for the robot.
BOUNDS = {'Hip_Flex': (-35.0, 120.0), 'Hip_Abd': (-25.0, 45.0), 'Knee': (-2.0, 140.0), 'Ankle_Flex': (-50.0, 20.0)}


def clamp_bounds(names, x):
    return [min(max(v, BOUNDS[k][0]), BOUNDS[k][1]) if k in BOUNDS else v for k, v in zip(names, x)]


def solve(side, unknowns, fixed, height, lean_rad, target_ankle, target_up, root_free=False, iters=30):
    """Damped least squares on `unknowns` (keys of LEG, plus 'height' when root_free) so the Ankle_Inv origin
    reaches `target_ankle` and the sole normal points along `target_up`. Returns (angles, height, error_m)."""
    angles = dict(fixed)
    up_local = BONES[f'Ankle_Inv.{side}'].matrix_local.inverted().to_3x3() @ Vector((0, 0, 1))
    names = list(unknowns) + (['height'] if root_free else [])
    x = [angles.get(k, 0.0) if k != 'height' else height for k in names]

    def residual(xv):
        a = dict(angles)
        h = height
        for k, v in zip(names, xv):
            if k == 'height':
                h = v
            else:
                a[k] = v
        m = fk(side, a, h, lean_rad)['Ankle_Inv']
        p = m.translation
        up = (m.to_3x3() @ up_local).normalized()
        c = up.cross(target_up)
        return [p.x - target_ankle.x, p.y - target_ankle.y, p.z - target_ankle.z, c.x * 0.3, c.y * 0.1]

    lam = 1e-3
    for _ in range(iters):
        r = residual(x)
        cost = sum(v * v for v in r)
        jac = []
        for i in range(len(x)):
            step = 1e-4 if names[i] == 'height' else 1e-2
            xp = list(x)
            xp[i] += step
            rp = residual(xp)
            jac.append([(rp[j] - r[j]) / step for j in range(len(r))])
        n = len(x)
        jtj = [[sum(jac[a][k] * jac[b][k] for k in range(len(r))) + (lam if a == b else 0.0) for b in range(n)] for a in range(n)]
        jtr = [sum(jac[a][k] * r[k] for k in range(len(r))) for a in range(n)]
        delta = Matrix(jtj).inverted_safe() @ Vector(jtr) if n > 1 else Vector([jtr[0] / jtj[0][0]])
        xn = clamp_bounds(names, [x[i] - delta[i] for i in range(n)])
        rn = residual(xn)
        if sum(v * v for v in rn) < cost:
            x, lam = xn, lam * 0.5
        else:
            lam *= 4.0
        if cost < 1e-12:
            break
    r = residual(x)
    out = dict(angles)
    h = height
    for k, v in zip(names, x):
        if k == 'height':
            h = v
        else:
            out[k] = v
    return out, h, math.sqrt(r[0] ** 2 + r[1] ** 2 + r[2] ** 2)


# ----------------------------------------------------------------------------------------------- gait build
def foot_target(side, gait, q, sole_z, hip_y, extra_pitch=0.0):
    """Stance foot at stance fraction q: (ankle position, sole up). The toe edge moves back at the gait speed."""
    T = gait['keys'] / FPS
    stance_s = gait['duty'] * T
    travel = gait['speed'] * stance_s
    rest_ankle = ANKLE_REST[side]
    toe = toe_edge(side, sole_z)
    # Contact: the ankle `contact_ahead` m in front of the hip (forward = -Y).
    ankle_y0 = hip_y - gait['contact_ahead']
    dy = travel * q  # backward slide (+Y)
    h0, h1 = gait['heel_rise']
    pitch = gait['toe_off_pitch'] * smoothstep(h0, h1, q) + extra_pitch
    if gait['forefoot'] > 0.0:
        pitch += gait['forefoot'] * (1.0 - smoothstep(0.0, 0.25, q))
    rot = Matrix.Rotation(math.radians(pitch), 4, 'X')
    # Flat foot at rest height, shifted; then rolled about the toe edge.
    offset = Vector((0.0, ankle_y0 - rest_ankle.y + dy, sole_z - sole_z))
    toe_now = toe + offset
    ankle_flat = rest_ankle + offset
    ankle = toe_now + rot.to_3x3() @ (ankle_flat - toe_now)
    up = rot.to_3x3() @ Vector((0, 0, 1))
    return ankle, up, -pitch


def stance_fraction(gait, phase):
    return phase / gait['duty'] if phase < gait['duty'] else None


def build(name, gait, sole_z, report):
    n = gait['keys']
    lean = math.radians(gait['lean_deg'])
    hip_y = BONES['Hip_Flex.L'].matrix_local.translation.y
    T = n / FPS
    frames = []
    # Pass 1: the Root height from the leg earliest in its stance (the supporting leg), solved with the stance knee
    # curve and the Root free; the second half of stance mirrors the first (spring-mass / inverted pendulum
    # symmetry about mid stance), so a trailing foot never pulls the pelvis down: it rolls onto its toes instead.
    def early_height(side, q):
        qe = min(q, 1.0 - q)
        ph = qe * gait['duty']
        ankle, up, _ = foot_target(side, gait, qe, sole_z, hip_y)
        fixed = {'Knee': gait['stance_knee'](ph), 'Hip_Abd': gait['hip_abd'], 'Hip_Flex': gait['hip'](ph),
                 'Ankle_Flex': gait['ankle'](ph)}
        _, h, _ = solve(side, ['Hip_Flex', 'Hip_Abd', 'Ankle_Flex'], fixed, 0.0, lean, ankle, up, root_free=True)
        return h

    heights = []
    for k in range(n):
        p = k / n
        stance = []
        for side, shift in zip(SIDES, (0.0, 0.5)):
            q = stance_fraction(gait, (p - shift) % 1.0)
            if q is not None:
                stance.append((q, side))
        heights.append(early_height(min(stance)[1], min(stance)[0]) if stance else None)
    # Flight frames: ballistic arc between the neighbouring stance heights.
    known = [i for i, h in enumerate(heights) if h is not None]
    for i, h in enumerate(heights):
        if h is not None:
            continue
        before = max((j for j in known if j < i), default=max(known) - n)
        after = min((j for j in known if j > i), default=min(known) + n)
        hb, ha = heights[before % n], heights[after % n]
        span = (after - before) / FPS
        t = (i - before) / FPS
        heights[i] = lerp(hb, ha, t / span) + 0.5 * G * t * (span - t)
    # Smooth the loop (3-tap periodic), so the Root path has no kinks at double support.
    # Never above the solved height (a raised pelvis could not reach the planted foot).
    heights = [min(heights[i], (heights[(i - 1) % n] + 2 * heights[i] + heights[(i + 1) % n]) / 4.0) for i in range(n)]
    # Pass 2: every leg at the smoothed heights: stance by IK (knee free), swing = table + correction.
    poses = {s: [None] * n for s in SIDES}
    for side, shift in zip(SIDES, (0.0, 0.5)):
        for k in range(n):
            ph = ((k / n) - shift) % 1.0
            q = stance_fraction(gait, ph)
            if q is None:
                continue
            fixed = {'Knee': gait['stance_knee'](ph), 'Hip_Abd': gait['hip_abd'], 'Hip_Flex': gait['hip'](ph),
                     'Ankle_Flex': gait['ankle'](ph), 'Hip_Rot': 0.0, 'Ankle_Inv': 0.0}
            extra = 0.0
            while True:
                ankle, up, toe = foot_target(side, gait, q, sole_z, hip_y, extra)
                a, _, err = solve(side, ['Hip_Flex', 'Hip_Abd', 'Knee', 'Ankle_Flex'], fixed, heights[k], lean, ankle, up)
                a['Toe'] = toe
                # Out of reach (a trailing foot): roll further onto the toes, 1 degree at a time.
                if err < 0.002 or extra >= 50.0:
                    break
                extra += 1.0
            poses[side][k] = (a, err)
        # Toe-off and contact poses (stance ends / starts) for the swing correction.
        stance_keys = [k for k in range(n) if poses[side][k] is not None]
        for k in range(n):
            if poses[side][k] is not None:
                continue
            ph = ((k / n) - shift) % 1.0
            # Last stance frame before, first after (cyclic).
            kb = max((j for j in stance_keys if j < k), default=max(stance_keys) - n)
            ka = min((j for j in stance_keys if j > k), default=min(stance_keys) + n)
            pb, pa = poses[side][kb % n][0], poses[side][ka % n][0]
            phb, pha = ((kb / n) - shift) % 1.0, ((ka / n) - shift) % 1.0
            u = (k - kb) / (ka - kb)
            fade_out, fade_in = 1.0 - smoothstep(0.0, 0.45, u), smoothstep(0.55, 1.0, u)
            a = {'Hip_Rot': 0.0, 'Ankle_Inv': 0.0, 'Hip_Abd': gait['hip_abd'],
                 'Toe': pb['Toe'] * (1.0 - smoothstep(0.0, 0.35, u)) + pa['Toe'] * smoothstep(0.65, 1.0, u)}
            # The research curve, joined to the IK poses at toe-off and contact by corrections that fade over
            # the first and last part of the swing (mid swing is the curve itself).
            for key, curve in (('Hip_Flex', gait['hip']), ('Knee', gait['knee']), ('Ankle_Flex', gait['ankle'])):
                a[key] = curve(ph) + (pb[key] - curve(phb)) * fade_out + (pa[key] - curve(pha)) * fade_in
            # Never hyperextend the swinging knee (the joined curves can dip a few degrees under 0).
            a['Knee'] = max(a['Knee'], BOUNDS['Knee'][0])
            # Clearance: lift the swing foot (more hip and knee flexion) until its sole clears the ground.
            for _ in range(60):
                m = fk(side, a, heights[k], lean)['Ankle_Inv']
                low = min(p.z for p in sole_world(side, m)) - sole_z
                if low >= gait['clearance_m'] * min(1.0, 4.0 * min(u, 1.0 - u)):
                    break
                a['Knee'] += 2.0
                a['Hip_Flex'] += 1.0
            poses[side][k] = (a, 0.0)
    if '--debug' in ARGS:
        for k in range(n):
            row = [f'{k:2d}', f'h {heights[k] * 1000:7.1f}']
            for side, shift in zip(SIDES, (0.0, 0.5)):
                ph = ((k / n) - shift) % 1.0
                a, e = poses[side][k]
                m = fk(side, a, heights[k], lean)['Ankle_Inv']
                low = min(p.z for p in sole_world(side, m)) - sole_z
                st = 'S' if stance_fraction(gait, ph) is not None else 'w'
                row.append(f"{side}{st} ph {ph:.2f} toe {a.get('Toe', 0.0):5.1f} hip {a['Hip_Flex']:6.1f} abd {a['Hip_Abd']:5.1f} knee {a['Knee']:6.1f} ank {a['Ankle_Flex']:6.1f} sole {low * 1000:7.1f} err {e * 1000:5.1f}")
            print('DBG', name, ' | '.join(row))
    # Report: stance slide speed, sinking, clearance, bob.
    deepest, clearance, slide = 1.0, 1.0, []
    for side, shift in zip(SIDES, (0.0, 0.5)):
        prev = None
        for k in range(n):
            ph = ((k / n) - shift) % 1.0
            m = fk(side, poses[side][k][0], heights[k], lean)['Ankle_Inv']
            pts = sole_world(side, m)
            low = min(p.z for p in pts) - sole_z
            deepest = min(deepest, low)
            if stance_fraction(gait, ph) is None:
                clearance = min(clearance, low)
            else:
                mid = sum(pts, Vector()) / len(pts)
                q = stance_fraction(gait, ph)
                flat = q is not None and q < gait['heel_rise'][0] and (gait['forefoot'] == 0.0 or q > 0.3)
                if prev is not None and flat and stance_fraction(gait, ((k - 1) / n - shift) % 1.0) is not None:
                    slide.append((mid.y - prev.y) * FPS)
                prev = mid
    report[name] = dict(
        speed=gait['speed'], cycle_s=T, stride_m=gait['speed'] * T, cadence_spm=120.0 / T,
        deepest_mm=round(deepest * 1000, 2), swing_clearance_mm=round(clearance * 1000, 1),
        stance_slide_mps=[round(v, 3) for v in slide][:6], bob_mm=round((max(heights) - min(heights)) * 1000, 1),
        root_mean_mm=round(sum(heights) / n * 1000, 1),
        ik_error_mm=round(max(e for s in SIDES for (_, e) in poses[s]) * 1000, 2),
        knee_range=[round(min(poses[s][k][0]['Knee'] for s in SIDES for k in range(n)), 1),
                    round(max(poses[s][k][0]['Knee'] for s in SIDES for k in range(n)), 1)],
        hip_range=[round(min(poses[s][k][0]['Hip_Flex'] for s in SIDES for k in range(n)), 1),
                   round(max(poses[s][k][0]['Hip_Flex'] for s in SIDES for k in range(n)), 1)],
        ankle_range=[round(min(poses[s][k][0]['Ankle_Flex'] for s in SIDES for k in range(n)), 1),
                     round(max(poses[s][k][0]['Ankle_Flex'] for s in SIDES for k in range(n)), 1)],
    )
    return poses, heights, lean


# ----------------------------------------------------------------------------------------------- keying
RELAXED = {}


def relaxed_values():
    for side, action_name in zip(SIDES, ('L3_Pose_Relaxed', 'R3_Pose_Relaxed')):
        act = bpy.data.actions[action_name]
        vals = {}
        for layer in act.layers:
            for strip in layer.strips:
                for bag in strip.channelbags:
                    for fc in bag.fcurves:
                        vals[(fc.data_path, fc.array_index)] = fc.evaluate(1.0)
        RELAXED[side] = vals


def set_pose(poses, heights, lean, k, gait):
    n = gait['keys']
    for pb in POSE:
        pb.rotation_euler = (0.0, 0.0, 0.0)
        pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        pb.location = (0.0, 0.0, 0.0)
        pb.scale = (1.0, 1.0, 1.0)
    root = POSE['Root']
    root.location = (0.0, heights[k % n], 0.0)
    root.rotation_quaternion = Quaternion(Vector((1, 0, 0)), lean)
    for side in SIDES:
        a, _ = poses[side][k % n]
        for (name, index, sign), key in zip(leg_chain(side), LEG):
            e = list(POSE[name].rotation_euler)
            e[index] = math.radians(a[key] * sign)
            POSE[name].rotation_euler = e
        for toe in TOES:
            name, index, sign = joint_info(side, toe)
            e = list(POSE[name].rotation_euler)
            e[index] = math.radians(a.get('Toe', 0.0) * sign)
            POSE[name].rotation_euler = e
    # Relaxed hands (and their elbow 10 deg base), then the swing.
    for side in SIDES:
        for (path, index), value in RELAXED[side].items():
            ARM.path_resolve(path)[index] = value
    p = k / n
    mean, amp = gait['shoulder']
    emean, eamp = gait['elbow']
    for side, fwd_phase in (('L', 0.5), ('R', 0.0)):
        # Forward-most at the opposite foot's contact.
        c = math.cos(2.0 * math.pi * (p - fwd_phase))
        pitch = POSE[f'Shoulder_Pitch.{side}']
        sign = float(pitch.bone.get('pitch_forward_sign', 1.0))
        e = list(pitch.rotation_euler)
        e[1] = math.radians((mean + amp * c) * sign)
        pitch.rotation_euler = e
        name, index, esign = arm_info(side, 'Elbow')
        e = list(POSE[name].rotation_euler)
        e[index] = math.radians((emean + eamp * c) * esign)
        POSE[name].rotation_euler = e


def key_all(action, frame):
    for pb in POSE:
        group = pb.name
        if pb.rotation_mode == 'QUATERNION':
            pb.keyframe_insert('rotation_quaternion', frame=frame, group=group)
        else:
            pb.keyframe_insert('rotation_euler', frame=frame, group=group)
        pb.keyframe_insert('location', frame=frame, group=group)
        pb.keyframe_insert('scale', frame=frame, group=group)


def bake_driven():
    """Driven values (helpers, link, tuck, plates) after an update, as plain values (drivers lag one update)."""
    out = {}
    ad = ARM.animation_data
    for d in ad.drivers:
        out[(d.data_path, d.array_index)] = ARM.path_resolve(d.data_path)[d.array_index]
    return out


def author(name, poses, heights, lean, gait):
    if name in bpy.data.actions:
        bpy.data.actions.remove(bpy.data.actions[name])
    action = bpy.data.actions.new(name)
    action.use_fake_user = True
    ARM.animation_data_create()
    n = gait['keys']
    drivers = list(ARM.animation_data.drivers)
    for k in range(n + 1):
        # Pose with no action assigned (an assigned action would overwrite the pose on every update), let the
        # drivers evaluate, freeze their values, then key everything with the action assigned and no update.
        ARM.animation_data.action = None
        for d in drivers:
            d.mute = False
        set_pose(poses, heights, lean, k, gait)
        bpy.context.view_layer.update()
        bpy.context.view_layer.update()
        driven = bake_driven()
        for d in drivers:
            d.mute = True
        for (path, index), value in driven.items():
            ARM.path_resolve(path)[index] = value
        ARM.animation_data.action = action
        key_all(action, k + 1)
    ARM.animation_data.action = None
    for d in drivers:
        d.mute = False
    for layer in action.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for fc in bag.fcurves:
                    for kp in fc.keyframe_points:
                        kp.interpolation = 'LINEAR'
    return action


def main():
    for name in [b.name for b in BONES]:
        REST_LOCAL[name] = rest_local(name)
    sole_z = collect_soles()
    relaxed_values()
    report = {'sole_z_rest_m': sole_z}
    built = {}
    for name, gait in GAITS.items():
        built[name] = build(name, gait, sole_z, report)
        print('CYCLE', name, json.dumps(report[name]))
    if '--save' in ARGS:
        for name, gait in GAITS.items():
            poses, heights, lean = built[name]
            author(name, poses, heights, lean, gait)
        for pb in POSE:
            pb.rotation_euler = (0.0, 0.0, 0.0)
            pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
            pb.location = (0.0, 0.0, 0.0)
            pb.scale = (1.0, 1.0, 1.0)
        bpy.context.view_layer.update()
        # One unversioned file: no .blend1 backup next to it.
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_mainfile(compress=True)
        print('SAVED', bpy.data.filepath)
    if '--report' in ARGS:
        path = ARGS[ARGS.index('--report') + 1]
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(report, f, indent=1)


main()
