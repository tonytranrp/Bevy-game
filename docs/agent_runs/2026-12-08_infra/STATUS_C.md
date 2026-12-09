# STATUS C (Sentinel in the game)

- phase 1 done.
- Done: 47c2f96 (C1-C6 + C8), c202dce (independent review fixes, dev run tools, LOG with runtime + perf).
- Last gates (c202dce): clippy -D warnings clean default + dev; cargo test 378 passed; --features dev 381 passed.
  Golden: 144 samples, off-axis 0.0000 deg, helpers 0.0001 deg, link at keys 0.0001 deg, baked link between keys up to 5.00 deg.
- Runtime: Sentinel bound, walk/sprint/jump(1)/land(1)/crouch seen; GPU ~15.4 ms vs capsule ~7.9 ms (Sentinel ~+7.5 ms).
- Open for COORD: SpawnPlayerRequested unhandled (final pass); camera.ron target_height_m 1.9 would cover the hood;
  LOD / shadow proxy for the 1.2M-triangle model; REPORT.md could not be written by the subagent harness (report = final reply).
- Blockers: none.
