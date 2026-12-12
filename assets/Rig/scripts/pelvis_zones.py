"""Zone assignment of the pelvis region of Body_Torso from the plate map (system Python + numpy):

    python -B pelvis_zones.py PLATES_DIR OUT.npz

Zones follow whole plates of the watershed plate map (pelvis_plates.py), so every zone border lies on a groove
bottom. Lists below were chosen from the labelled ortho renders (_inspection_pelvis/plan). The narrow channel
between the two butt plates (the spine / tailbone section) is cut per 2 mm height slice at the two groove-bottom
ridges of the groove score (left and right local maxima), so it follows the real channel, not a straight line.
"""

import sys

import numpy as np

ZONES = ['TORSO', 'BELT', 'CENTRE', 'L_BACK', 'L_SIDE', 'R_BACK', 'R_SIDE', 'CAP_LEG_L', 'CAP_LEG_R', 'CAP_POUCH']
Z = {n: i for i, n in enumerate(ZONES)}

# Plate labels of the plate map run `plates3` (T_MARK -0.01, MIN_SIZE 15). Must be re-checked if that run changes.
LISTS = {
    'CENTRE': [30, 46, 53, 38, 39, 54],
    'L_BACK': [52, 65, 81],
    'R_BACK': [21, 15, 12],
    'L_SIDE': [57, 73, 69, 70, 63],
    'R_SIDE': [1, 36, 23, 22, 18, 31, 37],
    'BELT': [76, 2, 79, 83],
}
BELT_Z = (0.105, 0.205)   # labels with centroid z inside this band and not listed above -> BELT
# The upper side plates (76 / 2) and the bolt plates under the belt (79, 83) stay on the belt: a fixed hanger row
# that also carries the pouch stumps, so only the lower row (thigh-top band, front strips, butt plates) moves.
SPINE_LABELS = [52, 21, 53]


def assign(z):
    flab, fc, cap = z['flab'], z['fcent'], z['cap']
    nl = int(flab.max()) + 1
    lab_zone = np.full(nl, Z['TORSO'])
    listed = set()
    for name, labs in LISTS.items():
        for lab in labs:
            lab_zone[lab] = Z[name]
            listed.add(lab)
    for lab in range(nl):
        if lab in listed:
            continue
        m = flab == lab
        if m.sum() == 0:
            continue
        cz = fc[m, 2].mean()
        if BELT_Z[0] <= cz <= BELT_Z[1]:
            lab_zone[lab] = Z['BELT']
    zone = np.where(flab >= 0, lab_zone[np.maximum(flab, 0)], Z['TORSO'])
    zone[cap == 'leg_L'] = Z['CAP_LEG_L']
    zone[cap == 'leg_R'] = Z['CAP_LEG_R']
    zone[np.char.startswith(cap.astype(str), 'pouch')] = Z['CAP_POUCH']
    # spine channel: per 2 mm slice, ridges of s left / right of the channel centre
    w, s, lab = z['wco'], z['s'], z['label']
    vm = np.isin(lab, SPINE_LABELS) & (np.abs(w[:, 0]) < 0.022) & (w[:, 1] > 0.03)
    zs = np.arange(-0.016, 0.115, 0.002)
    lo, hi = np.full(len(zs), np.nan), np.full(len(zs), np.nan)
    for i, zz in enumerate(zs):
        sel = vm & (np.abs(w[:, 2] - zz) < 0.0015)
        if sel.sum() < 8:
            continue
        xs, ss = w[sel, 0], s[sel]
        groove = ss > 0.02
        if groove.sum() < 2:
            continue
        xc = np.average(xs[groove], weights=ss[groove])
        left = xs < xc - 0.001
        right = xs > xc + 0.001
        if left.any() and right.any():
            lo[i] = xs[left][np.argmax(ss[left])]
            hi[i] = xs[right][np.argmax(ss[right])]
    ok = ~np.isnan(lo)
    # median smoothing over 5 slices
    def med(a):
        out = a.copy()
        for i in range(len(a)):
            win = a[max(0, i - 2):i + 3]
            win = win[~np.isnan(win)]
            if len(win):
                out[i] = np.median(win)
        return out
    lo, hi = med(lo), med(hi)
    fm = np.isin(flab, SPINE_LABELS) & (fc[:, 1] > 0.03) & (fc[:, 2] > zs[0]) & (fc[:, 2] < zs[-1])
    lo_f = np.interp(fc[:, 2], zs[ok], lo[ok])
    hi_f = np.interp(fc[:, 2], zs[ok], hi[ok])
    spine = fm & (fc[:, 0] >= lo_f) & (fc[:, 0] <= hi_f)
    zone[spine] = Z['CENTRE']
    # butt faces on the wrong side of the channel (watershed spill) -> the plate of their side
    spill_l = fm & ~spine & (fc[:, 0] > hi_f) & (zone == Z['R_BACK'])
    spill_r = fm & ~spine & (fc[:, 0] < lo_f) & (zone == Z['L_BACK'])
    zone[spill_l] = Z['L_BACK']
    zone[spill_r] = Z['R_BACK']
    info = {'spine_faces': int(spine.sum()), 'spill_l': int(spill_l.sum()), 'spill_r': int(spill_r.sum()),
            'channel_width_mm': [float(np.nanmin(hi - lo) * 1000), float(np.nanmax(hi - lo) * 1000)]}
    return zone, lab_zone, info


if __name__ == '__main__':
    z = np.load(sys.argv[1] + '/plates.npz')
    zone, lab_zone, info = assign(z)
    np.savez_compressed(sys.argv[2], zone=zone, lab_zone=lab_zone)
    counts = {ZONES[i]: int((zone == i).sum()) for i in range(len(ZONES))}
    print('ZONES', counts, info)
    print('BELT labels', [i for i, v in enumerate(lab_zone) if v == Z['BELT']])
