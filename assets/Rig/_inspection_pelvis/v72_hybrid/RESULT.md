# v7.2 hybrid attempt (COORD round 3) - REJECTED, rig stays v7.1

Built by `scripts/pelvis_hybrid.py` on the v6 blend (pelvis unsplit, no walls / shells / fills): one skinned
`Pelvis_Armour`; every plate rigid inside on its bone (side plate on the hip pivot, butt plate hinged at its top
edge), and a smoothstep zone field (top 4 influences, normalised) blending each plate into its neighbours and into
the cuff / thigh (Hip_Rot) over a BAND, so the leg-opening rim never opens. Measured with the 7.3 harness (left
leg, 21 poses, GAME; summary_hybrid.json, *.csv):

| Build | crossing median flex / abd / rot (px) | see-through max (px) | band stretch at flex 5 / 35 / 65 / 95 |
|---|---|---|---|
| v6 (skinned cuff band) | 138 / 137 / 164 | 10 | 0.09 / 0.65 / 1.2 / 1.8 |
| v7.1 (rigid split + shells) | 100 / 98 / 162 | 74 at 110 | 0 |
| hybrid, band 25 mm, k = v7.1 (side 0.7/0.15/0.1, back 0.15/0.05/0.05) | 153 / 302 / 293 | 1,029 | 0.32 / 2.63 / 4.81 / 6.59 |
| hybrid, band 25 mm, side k 0.2/0.1/0.1 | 210 / 304 / 293 | 732 | 0.30 / 2.37 / 4.33 / 5.92 |
| hybrid, band 60 mm, side k 0.2/0.1/0.1 | 248 / 392 / 383 | 1,429 | 0.45 / 4.47 / 8.34 / 11.59 |

Why it cannot pass the stretch gate: a skinned border between two rigid parts that turn by dtheta relative to each
other about an axis r metres away stretches by about dtheta x r / band. The leg-opening seam sits r ~ 0.10 m from
the hip pivot and the cuff turns ~0.3-0.9 x 110 deg relative to any plate with k < 1, so a 25 mm band needs
2-6x stretch (measured 6.6 at 95 deg) and <= 30 % would need dtheta < 5 deg. Wider bands do not help with a
Euclidean field (they leak across the thin crotch / thigh gaps: 11.6 at 60 mm). It is the v6 rubber the user
rejected, now on the plates themselves (triptych_butt_flex.jpg right column: smeared, streaked butt plates and
torn flaps at flex 90 / 110).

Pictures (columns v6 | v7.1 | hybrid): triptych_butt_flex.jpg (flex 60 / 90 / 110), triptych_side_motor.jpg
(flex 60 / 90 / 110, abd 35, rot +-30; the hybrid has no motor window), triptych_abd_rot.jpg,
triptych_cycles.jpg (Walk / Run / Crouch).

What v7.1 still needs (not done, scoped out by "stop"): the drum on the THIGH side (stator on Hip_Rot, rotor on a
follower that turns by -flex) so the window can never leave it; fills sampling the armour texture (UVs transferred
from the plate above) instead of the dark glossy Meshy atlas; the whole-face zigzag of exposed plate borders
smoothed (<= 1.5 mm border moves).
