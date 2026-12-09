"""Minimal, dependency-free reader for the Sentinel rig glb (standard library only).

Used offline by `extract.py` (golden fixture) and `measure_clips.py` (stride / contact / size numbers in
`assets/config/character.ron`). Never imported by the game or by `cargo test`.

Covers exactly what the rig export uses: a binary glTF 2.0 file, float32 accessors (positions, keyframe
times, translations, rotations, scales), LINEAR (rotation: slerp) and STEP samplers, one scene.

Conventions: quaternions are (x, y, z, w) tuples; vectors are (x, y, z) tuples; glTF space (Y up).
"""

import json
import math
import struct

# ----------------------------------------------------------------------------- vector / quaternion maths


def q_mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )


def q_conj(q):
    return (-q[0], -q[1], -q[2], q[3])


def q_norm(q):
    n = math.sqrt(sum(c * c for c in q))
    return tuple(c / n for c in q)


def q_rotate(q, v):
    p = q_mul(q_mul(q, (v[0], v[1], v[2], 0.0)), q_conj(q))
    return (p[0], p[1], p[2])


def q_axis_angle(axis, angle):
    s = math.sin(angle / 2.0)
    return (axis[0] * s, axis[1] * s, axis[2] * s, math.cos(angle / 2.0))


def q_angle_between(a, b):
    """Angle (radians) of the rotation taking a to b (q and -q are the same rotation)."""
    d = abs(sum(x * y for x, y in zip(a, b)))
    return 2.0 * math.acos(min(1.0, d))


def q_slerp(a, b, t):
    dot = sum(x * y for x, y in zip(a, b))
    if dot < 0.0:
        b = tuple(-c for c in b)
        dot = -dot
    if dot > 0.9995:
        return q_norm(tuple(x + t * (y - x) for x, y in zip(a, b)))
    theta = math.acos(dot)
    s = math.sin(theta)
    wa = math.sin((1.0 - t) * theta) / s
    wb = math.sin(t * theta) / s
    return tuple(wa * x + wb * y for x, y in zip(a, b))


def v_add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def v_sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def v_scale(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def v_mul(a, b):
    return (a[0] * b[0], a[1] * b[1], a[2] * b[2])


def v_dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def v_len(a):
    return math.sqrt(v_dot(a, a))


def v_norm(a):
    n = v_len(a)
    return (a[0] / n, a[1] / n, a[2] / n)


# ----------------------------------------------------------------------------- the file


class Glb:
    """A loaded glb: JSON, binary chunk, node tree, rest transforms."""

    def __init__(self, path):
        with open(path, 'rb') as f:
            data = f.read()
        magic, version, _length = struct.unpack_from('<III', data, 0)
        if magic != 0x46546C67 or version != 2:
            raise ValueError(f'{path}: not a glTF 2.0 binary (Git LFS pointer?)')
        json_len, _ = struct.unpack_from('<II', data, 12)
        self.json = json.loads(data[20:20 + json_len])
        bin_header = 20 + json_len
        _bin_len, _ = struct.unpack_from('<II', data, bin_header)
        self.bin_offset = bin_header + 8
        self.data = data
        self.nodes = self.json['nodes']
        self.parent = {}
        for index, node in enumerate(self.nodes):
            for child in node.get('children', []):
                self.parent[child] = index
        self.by_name = {node.get('name'): index for index, node in enumerate(self.nodes)}
        self.animations = {anim['name']: anim for anim in self.json.get('animations', [])}

    def accessor(self, index, rows=None):
        """Rows of an accessor (tuples): float32, or unsigned byte / short (normalized to 0..1 when the
        accessor says so). `rows` limits the read to those row indices."""
        acc = self.json['accessors'][index]
        view = self.json['bufferViews'][acc['bufferView']]
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[acc['type']]
        code, size, scale = {5126: ('f', 4, None), 5121: ('B', 1, 255.0), 5123: ('H', 2, 65535.0)}[acc['componentType']]
        offset = self.bin_offset + view.get('byteOffset', 0) + acc.get('byteOffset', 0)
        stride = view.get('byteStride', size * width)
        fmt = '<' + code * width
        indices = range(acc['count']) if rows is None else rows
        out = [struct.unpack_from(fmt, self.data, offset + k * stride) for k in indices]
        if scale is not None and acc.get('normalized', False):
            out = [tuple(c / scale for c in row) for row in out]
        return out

    def rest(self, node):
        """Rest (translation, rotation, scale) of a node index."""
        n = self.nodes[node]
        t = tuple(n.get('translation', (0.0, 0.0, 0.0)))
        r = tuple(n.get('rotation', (0.0, 0.0, 0.0, 1.0)))
        s = tuple(n.get('scale', (1.0, 1.0, 1.0)))
        return t, r, s

    def name(self, node):
        return self.nodes[node].get('name')

    def chain(self, node):
        """Node indices from the scene root down to `node` (inclusive)."""
        out = [node]
        while out[-1] in self.parent:
            out.append(self.parent[out[-1]])
        return list(reversed(out))

    def clip(self, name):
        return Clip(self, self.animations[name])


class Clip:
    """One animation: per node and path, keyframe times + values + interpolation."""

    def __init__(self, glb, anim):
        self.name = anim['name']
        self.channels = {}
        self.times = set()
        for channel in anim['channels']:
            sampler = anim['samplers'][channel['sampler']]
            times = [row[0] for row in glb.accessor(sampler['input'])]
            values = glb.accessor(sampler['output'])
            interpolation = sampler.get('interpolation', 'LINEAR')
            if interpolation not in ('LINEAR', 'STEP'):
                raise ValueError(f'{self.name}: interpolation {interpolation} not handled')
            key = (channel['target']['node'], channel['target']['path'])
            self.channels[key] = (times, values, interpolation)
            self.times.update(times)
        self.times = sorted(self.times)
        self.start = self.times[0]
        self.end = self.times[-1]

    def keyframe_times(self):
        """The union of every channel's keyframe times (sorted)."""
        return self.times

    def sample(self, node, path, time, default):
        """The channel value at `time` (clamped to the ends), or `default` when the node has no channel."""
        entry = self.channels.get((node, path))
        if entry is None:
            return default
        times, values, interpolation = entry
        if time <= times[0]:
            return tuple(values[0])
        if time >= times[-1]:
            return tuple(values[-1])
        hi = next(i for i, t in enumerate(times) if t >= time)
        lo = hi - 1
        if times[hi] == time:
            return tuple(values[hi])
        if interpolation == 'STEP':
            return tuple(values[lo])
        u = (time - times[lo]) / (times[hi] - times[lo])
        if path == 'rotation':
            return q_slerp(values[lo], values[hi], u)
        return tuple(a + u * (b - a) for a, b in zip(values[lo], values[hi]))

    def local(self, glb, node, time):
        """Local (translation, rotation, scale) of `node` at `time` (rest where the clip has no channel)."""
        t0, r0, s0 = glb.rest(node)
        return (
            self.sample(node, 'translation', time, t0),
            self.sample(node, 'rotation', time, r0),
            self.sample(node, 'scale', time, s0),
        )


def world_pose(glb, node, local_of):
    """World (translation, rotation, scale) of `node`, composing `local_of(index)` from the scene root.

    Scales are treated as per-axis (the rig's scales are 1 within 1e-6 except the shoulder tuck, which is
    uniform), so this is exact for this rig.
    """
    t, r, s = (0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0)
    for index in glb.chain(node):
        lt, lr, ls = local_of(index)
        t = v_add(t, q_rotate(r, v_mul(s, lt)))
        r = q_norm(q_mul(r, lr))
        s = v_mul(s, ls)
    return t, r, s


def rest_world(glb, node):
    return world_pose(glb, node, glb.rest)


def clip_world(glb, clip, node, time):
    return world_pose(glb, node, lambda index: clip.local(glb, index, time))


# ----------------------------------------------------------------------------- 4x4 matrices (column-major, as glTF)


def m_from_trs(t, r, s):
    x, y, z, w = r
    xx, yy, zz = x * x, y * y, z * z
    xy, xz, yz, wx, wy, wz = x * y, x * z, y * z, w * x, w * y, w * z
    rot = (
        1 - 2 * (yy + zz), 2 * (xy + wz), 2 * (xz - wy),
        2 * (xy - wz), 1 - 2 * (xx + zz), 2 * (yz + wx),
        2 * (xz + wy), 2 * (yz - wx), 1 - 2 * (xx + yy),
    )
    return (
        rot[0] * s[0], rot[1] * s[0], rot[2] * s[0], 0.0,
        rot[3] * s[1], rot[4] * s[1], rot[5] * s[1], 0.0,
        rot[6] * s[2], rot[7] * s[2], rot[8] * s[2], 0.0,
        t[0], t[1], t[2], 1.0,
    )


def m_mul(a, b):
    out = [0.0] * 16
    for col in range(4):
        for row in range(4):
            out[col * 4 + row] = sum(a[k * 4 + row] * b[col * 4 + k] for k in range(4))
    return tuple(out)


def m_point(m, p):
    return (
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    )


class Pose:
    """World matrices of every node for one pose (`local_of(index)` -> TRS), computed on demand."""

    def __init__(self, glb, local_of):
        self.glb = glb
        self.local_of = local_of
        self.cache = {}

    def world(self, node):
        if node not in self.cache:
            local = m_from_trs(*self.local_of(node))
            parent = self.glb.parent.get(node)
            self.cache[node] = local if parent is None else m_mul(self.world(parent), local)
        return self.cache[node]


class SkinSamples:
    """A subset of a skinned mesh's vertices with their joints and weights, for linear blend skinning."""

    def __init__(self, glb, node, max_samples):
        n = glb.nodes[node]
        skin = glb.json['skins'][n['skin']]
        self.joints = skin['joints']
        self.ibm = glb.accessor(skin['inverseBindMatrices'])
        self.name = n.get('name')
        self.points = []
        for prim in glb.json['meshes'][n['mesh']]['primitives']:
            attrs = prim['attributes']
            count = glb.json['accessors'][attrs['POSITION']]['count']
            step = max(1, count // max_samples)
            rows = list(range(0, count, step))
            pos = glb.accessor(attrs['POSITION'], rows)
            jts = glb.accessor(attrs['JOINTS_0'], rows)
            wts = glb.accessor(attrs['WEIGHTS_0'], rows)
            for p, j, w in zip(pos, jts, wts):
                self.points.append((p, [(int(ji), wi) for ji, wi in zip(j, w) if wi > 0.0]))

    def skinned(self, pose):
        """World positions of the samples in `pose`."""
        mats = {}
        out = []
        for p, influences in self.points:
            acc = (0.0, 0.0, 0.0)
            for joint, weight in influences:
                if joint not in mats:
                    mats[joint] = m_mul(pose.world(self.joints[joint]), self.ibm[joint])
                acc = v_add(acc, v_scale(m_point(mats[joint], p), weight))
            out.append(acc)
        return out
