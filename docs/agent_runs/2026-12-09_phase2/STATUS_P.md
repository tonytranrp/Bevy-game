# STATUS P

- Done: P1 d41d276, P5 ef99a4f, P2/P3/P4b/P8 7e6f2a2, R2-1/R2-4/R2-5 + P6 + P7 + P4a + LOD re-target 0f02828,
  pad grass clearing + GrassSun + dev placement fix 24e0815, P4 measurements b9e9283 (dev build, noisy),
  terrain shadow proxies bca429a (worst offender)
- Next: terrain visible-pass cost (needs COORD call on 1 px vs 2 px SSE), grass colour tuning,
  reservoir north-shore walls (P5), water ablation group, release baseline on a quiet machine
- Waiting on: M runs `mesh_lod dedupe` on Sentinel_Rig.glb (R2-6)
- Blockers: build lock queue; GPU shared with Blender (one LOD-off run died: DeviceLost out of memory)
