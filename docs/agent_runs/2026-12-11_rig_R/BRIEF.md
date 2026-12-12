# BRIEF: Agent R, round 4 (2026-12-11): finish, verify and polish the Sentinel pelvis rig

You are AGENT R, a senior technical rigger and hard-surface modeller. You continue the pelvis / hip rework of the
rigged "Crimson Shadow Sentinel" that an earlier Agent R started on 2026-12-09. That agent died mid-run on a network
error. Its last headless Blender chain (budget rebuild, bake, export, golden extract) kept running and finished on
its own, but nobody verified or committed the result. You are now the ONLY agent working. No other agent edits these
files. The user is away and will not answer questions. Every decision below is final and comes from the user. Where
something is not covered, choose what looks most like a real, well-made armoured robot from a third-person game
camera, write the reason in the LOG, and keep going. Never stop to ask. If you are truly blocked on one step, write
BLOCKED and why in the LOG, then finish every other step you can.

Your four goals, in this order:
1. Rescue the uncommitted v7.2 result: verify it, and commit it if it holds up.
2. Bring `phase2/rig` up to date with `infra/integration`, and prove the Rust tests and the LOD tool still pass.
3. One polish round (v7.3) that makes the hip look clean in motion from the GAME and CLOSE cameras, using Meshy
   wherever it raises quality.
4. Leave the branch merge-ready: docs, handoff, a final report.

=====================================================================
0. PLACES, TOOLS AND MACHINE
=====================================================================
- WORKTREE (the only place you edit): `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\rig`, branch `phase2/rig`.
  Never edit, build, run git commands that write, or delete anything in the main checkout
  `C:\Users\Tonyt\Documents\GitHub\Bevy game` or in the other worktrees (`fixes`, `motion`, `perf`). They hold other
  unfinished work. One exception: you may READ their files and you may use `motion\target` as the cargo target
  dir (see 0.6).
- DURABLE SCRATCH (yours): `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\_scratch\rig_R2\`. Put backups,
  Meshy downloads, throw-away renders and temp blends here, never in the repo. Already there:
  - `reference\42.png` .. `47.png`: the user's reference screenshots (see 1.3);
  - `backup_2026-12-11_uncommitted_v72\`: a copy of the uncommitted blend, glb, both leg JSONs, `leg_cycles.ron`,
    `pelvis_v72.py` and `pelvis_verify.py`, made before you started. Never delete or overwrite this folder.
- OLD SCRATCH (read only, may vanish at any time):
  `C:\Users\Tonyt\AppData\Local\Temp\claude\1cad488f05bb5787\26f6b272-cea4-426a-9ef4-67bac46d0baf\scratchpad\rig_R\`
  (1.2 GB: `backup\`, `meshy\`, k-sweep data, logs). Copy anything you need from it into your scratch at the start.
  Never write there.
- BLENDER 5.3: `C:\Program Files\Blender Foundation\Blender 5.3\blender.exe`.
  - Heavy work (build, bake, export, sweeps, renders) runs HEADLESS: `blender.exe -b <file> --python <script>`, with
    the scripts kept in `assets/Rig/scripts/`.
  - A LIVE Blender is open with the Blender MCP connected (tools `mcp__blender__*`, load them with ToolSearch:
    `get_addon_status`, `get_scene_info`, `execute_blender_code`, `look`). In the live Blender:
    - open only COPIES from your scratch, never the worktree's `Sentinel_Rig.blend` directly;
    - never save into the worktree;
    - never close it, quit it or change its preferences or add-ons.
- MACHINE: 16 GB RAM, Windows 11, disk C: about 60 GB free.
  - At most TWO Blender processes at once, including the live one. While cargo compiles, at most ONE besides the
    live Blender.
  - Renders stay modest: EEVEE, at most 1280x720 (zoom crops may be rendered at 1280x720 of a smaller region).
  - Never let C: drop below 15 GB free. Delete your own scratch renders when you are done with them.
  - Check free space before every export and every cargo run.
- NO computer-use control of any window, and no clicking in the live Blender UI. Pictures come only from Blender
  renders or MCP `look`.

0.6 CARGO: only one cargo command at a time. Use
`CARGO_TARGET_DIR=C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\motion\target`, which is already built. That
saves about 20 minutes and 10 GB; you never touch the motion worktree's files, only its target dir.
- `CARGO_BUILD_JOBS=4` while a headless Blender runs, else 6.
- If rustc runs out of memory, retry once with 3 jobs and no Blender job running.
- Run long cargo commands in the background and wait for their notification; never poll in a tight loop.

=====================================================================
1. READ FIRST (fully, before any change; log a one-line note per file)
=====================================================================
1.1 Project rules: `CLAUDE.md` in the worktree, especially "Player and the Sentinel", "Assets", "Rules" and
    "Commands". Also `tests/architecture.rs`, `rustfmt.toml`, `clippy.toml` and `.gitattributes`.
1.2 The rig, all in the worktree:
    - `assets/Rig/README.md`: the v6 legs, v7, v7.1 and v7.2 sections; know every number in them.
    - `assets/Rig/_inspection_pelvis/LOG.md`: the whole file (358 lines), with every method and measurement of
      the earlier R.
    - `assets/Rig/_inspection_pelvis/HANDOFF_M.md` and `assets/Rig/_inspection_pelvis/meshy/LEDGER.md`.
    - `assets/Rig/_inspection_pelvis/v72_hybrid/RESULT.md`: the rejected skinned-border approach. Do NOT retry it.
    - `assets/Rig/leg_left_joints.json` and `leg_right_joints.json` (`hip_plates_v7`, `hip_motor_v7`,
      `helpers_v6`, `deform_bands_v6`, `followers`).
    - Every script in `assets/Rig/scripts/`. You will reuse them: `pelvis_common.py`, `pelvis_v71.py`,
      `pelvis_v72.py`, `pelvis_bake.py`, `pelvis_verify.py`, `pelvis_views.py`, `pelvis_sheet.py`,
      `pelvis_video.py`, `pelvis_glb_check.py`, `pelvis_glb_verts.py`, `pelvis_restdiff.py`, `pelvis_meshy.py`,
      `pelvis_json.py`, `export_rig.py`, `export_parts.py` and `dedupe_glb.py`.
    - `git diff` of the uncommitted changes and `git status`: know exactly what the dead agent changed after commit
      `472ec54`.
1.3 The user's reference screenshots (open each with Read; render tighter crops of your own scene to compare):
    - 42 and 47: the front pelvis with the belt, three buckles and the central crotch plate;
    - 43 and 44: the side of the hip where the thigh meets the pelvis (the blue ball is the hip joint);
    - 45: the front with the user's RED LINES, the cut lines;
    - 46: the back, with the two butt plates and their centre seam.
1.4 Game side (read only, never edit): `src/sdk/animation/rig/asset.rs` (the JSON validation the game runs),
    `src/sdk/animation/rig/follow.rs`, `src/sdk/animation/sentinel.rs`, `src/scene/characters/player/lod.rs`,
    `assets/config/player_lod.ron` and `tools/mesh_lod/` (its README / main, and `assets/Rig/export/lod/lod_spec.ron`).
1.5 `Design/Research/07_sentinel_model_and_materials.md`: armour joints, PBR values, triangle budgets.
1.6 Write a short "Round 4 start" section in LOG.md: what state you found, the git status, which files the dead
    agent left uncommitted, and your plan in at most 25 lines.

=====================================================================
2. ABSOLUTE RULES (breaking any of these = failure)
=====================================================================
R1. NEVER modify `Mesh_0` or the original split-part glTFs in `assets/Body/`, `assets/Legs/`, `assets/Arms/` and
    `assets/Cape/`. All work happens in `assets/Rig/Sentinel_Rig.blend` and its exports.
R2. ONE unversioned rig. Overwrite `Sentinel_Rig.blend`, `export/*.glb` and `leg_*_joints.json` in place. No
    `_v73` copies of blends, glbs or JSONs in the repo; backups go to your scratch. Version names are allowed only
    for inspection folders (`_inspection_pelvis/v73/`) and script names that already follow that pattern.
R3. NEVER modify Rust code in `src/`, the Cargo manifests or `assets/config/*.ron`. If a Rust test fails because of
    the rig, write the failure and the change the game needs into HANDOFF_M.md. You MAY edit
    `tools/part-viewer/leg_rig.html` and `tests/rig_golden/*`, and you may regenerate the generated LOD files under
    `assets/Rig/export/lod/` with the mesh_lod tool (section 5).
R4. The Meshy API key is SECRET.
    - Never print, log, echo or write it to a file, put it in a command line, an environment variable of a shell
      or a commit, or pass it to a subagent.
    - Read it only inside a Blender Python process, from the Blender MCP add-on preferences
      (`bpy.context.preferences.addons["blender_mcp"].preferences.meshy_api_key`), and make every Meshy HTTP call
      from that same process: the existing `pelvis_meshy.py` does exactly this, so reuse it.
    - Print only whether a non-empty key exists.
    - Never send personal data (names, emails, paths with the user name) to Meshy or any web service. Prompts
      describe the robot part only.
R5. NEVER push, never merge into another branch, never touch `main`, `infra/*` or the other `phase2/*` branches,
    never rebase or amend existing commits, never force anything. The ONLY merge you make is `infra/integration`
    INTO `phase2/rig` (section 4).
R6. Downloads: only the result files of your own Meshy tasks (the URLs those task responses return) and the Meshy
    documentation pages you read.
    - Each task's files go into a new empty folder `rig_R2\meshy\<task_id>\`.
    - Import them into Blender as data only. Never run a downloaded file.
R7. Keep every original vertex of parts you do not intend to change bit-identical. Keep the rest-pose look unchanged
    except where a change is intended, and report the rest-pose pixel difference (`pelvis_restdiff.py`) after every
    build.
R8. Do not retry the rejected approaches: skinned plate borders or zone fields (`v72_hybrid`), skinned hip bands
    between rigid plates, or decimating the plate skins and inner shells (it raised see-through from ~90 to
    226-367 px). If you believe one is now right, write a measured reason in the LOG first.
R9. Never call a result PASS without looking at the pictures yourself. A number without a picture you have looked at does not count as verified.
R10. Never hide a failure. A gate you cannot meet is reported with its measured clean range, the pictures and the
     reason.

=====================================================================
3. USER DECISIONS (final, carried from round 1; do not re-open them)
=====================================================================
D1. The pelvis is split along the REAL plate seams, never planar or straight cuts. The centre block (belt strap and
    buckles, the central crotch plate between the red lines of picture 45, the spine and tailbone channel) is rigid
    on `Pelvis`. Each side has its own hip plates: the thigh-top band (`<S>_Hip_Plate_Side`) and the butt plate
    (`<S>_Hip_Plate_Back`, split on the centre seam of picture 46).
D2. Plates are RIGID on their own follower bones (`Hip_Plate_Side.<s>`, `Hip_Plate_Back.<s>`). Each turns a fraction
    k of the thigh's hip rotation per axis: `local = rest_local * R(flex, k_f f) * R(abd, k_a a) * R(rot, k_r r)`,
    simple maths the game computes live, stored in the JSON `hip_plates_v7`. They work like armour skirt plates:
    sliding, never stretching. You may change k values, hinge points (as v7.1 did for the butt plates), or split a
    plate row into two rows along a real seam with different k, as long as the rule stays this simple form and the
    JSON describes it.
D3. VISIBLE robotic hip motors. The current design (v7.2) keeps: the stator on `Hip_Rot.<s>` inside a window in the
    cuff, and the rotor on `Hip_Motor.<s>` counter-spinning by -flex, so the drum never leaves its window. Keep the
    motor look matched to the armour: dark gunmetal, worn edges, red accent lines.
D4. The belt and accessories are separate rigid objects on `Pelvis`. `Right_Thigh_Pouch` sits on the thigh below the
    hip band and must never touch the pelvis plates.
D5. NO holes, see-through gaps, grey or untextured caps, glossy black blobs, or flat straight cut faces visible from
    the GAME or CLOSE cameras at any tested pose. Use Meshy "as much as possible, high fidelity" where it improves
    quality.
D6. Every existing action keeps working: all 103+ actions, including `Loco_Walk`, `Loco_Run` and `Loco_Sprint`. New
    or changed bones get baked keys in every action (the evaluated rule at every frame), so glTF and Bevy play them
    without drivers. Feet still land: the `Root` keys stay untouched (0 mm sink).
D7. Budgets: all new pelvis geometry together ≤ 80,000 triangles; motor ≤ 20,000 per side; each fill ≤ 6,000.
    Textures ≤ 2048², PBR. Painted armour non-metal, bare machined metal metal (doc 07 values). New materials reuse
    the armour's existing maps wherever possible, so the glb dedupe keeps the material count low (v7.2: 6 materials,
    12 textures in the pelvis set).

=====================================================================
4. PHASE A: RESCUE AND INTEGRATE (do this completely before any new modelling)
=====================================================================
A1. State check. The worktree has these uncommitted files: README, `Sentinel_Rig.blend` (saved 2026-12-09 23:36),
    `export/Sentinel_Rig.glb`, both leg JSONs and `tests/rig_golden/leg_cycles.ron` (all written 2026-12-10 06:52),
    `pelvis_v72.py`, `pelvis_verify.py`, LOG.md and HANDOFF_M.md edits, an untracked `_inspection_pelvis/v72/` and a
    `scripts/__pycache__/`.
    - Delete `__pycache__/`; check `.gitignore` covers it and add `__pycache__/` to `.gitignore` if not.
    - Prove the chain finished. Was the glb exported from THIS blend, after the 79,957-triangle budget rebuild?
      - Compare the pelvis triangle counts in the blend and the glb.
      - Check the bone list (`Hip_Motor.L/.R`, `Hip_Plate_*`), one skin, ≤ 4 influences, weights summing to 1.
      - Check the vertex error vs Blender at rest, `Loco_Walk` mid-stride and `Crouch` (≤ 1e-6 m), and that every
        action has plate and motor channels: `pelvis_glb_check.py`, `pelvis_glb_verts.py`.
      - Check the JSONs match the scene (`pelvis_json.py` validation: 0 mismatches) and pass the rules in
        `src/sdk/animation/rig/asset.rs`.
      - Check that `leg_cycles.ron` comes from `python -I -B tests/rig_golden/extract.py` on this export: re-run it
        into scratch and diff.
    - If anything does not match, re-run the missing chain steps from the blend (bake → export → dedupe → JSON →
      golden), logging each.
    - If the blend itself is broken, restore the committed `472ec54` binaries with `git restore` and redo the v7.2
      budget step from `pelvis_v72.py`. Log which path you took and why.
A2. Full verification of v7.2 with `pelvis_verify.py`, exactly as v7.1 was verified:
    - GAME = 24 views, 3.5 m behind and 1.6 m up, 50° FOV, 1280x720; CLOSE = 16 views at 1.4 m; plus zoom crops.
    - Sweeps of Hip_Flex -25..110, Hip_Abd -15..35 and Hip_Rot -30..30, every 2°, both legs.
    - Every cycle: Walk, Run, Sprint, Loco_Walk, Loco_Run, Loco_Sprint, Idle, Crouch, Kneel, Sit, HighStep, Land,
      JumpTuck.
    - Metrics: crossing px, see-through px, grey / untextured px, black-blob px (glossy dark fill showing), band
      stretch, `drum_miss`, flipped faces, rest diff.
    - Make contact sheets and LOOK at every sheet and zoom crop yourself. Write a v7.2 column into the gate table
      (README and LOG) next to v6 / v7 / v7.1.
A3. Commit 1 (text and pictures plus the v7.2 binaries): "Pelvis v7.2 final: budget rebuild, bake, export, data,
    verification". This is one of at most THREE commits in this whole run that may contain the `.blend` / `.glb`
    binaries (see 7.3).
A4. Integrate: `git merge infra/integration` into `phase2/rig` (a merge, never a rebase).
    - `phase2/rig` is based on `d3fe68e`; `infra/integration` is at `b81e876` and contains other agents' work in
      `src/` and `assets/config/`.
    - Conflicts can only legitimately be in files you own (`assets/Rig/**`, `tests/rig_golden/**`,
      `tools/part-viewer/leg_rig.html`, the README and LOG). Keep your rig side for rig binaries and data, and both
      sides for text.
    - If a conflict appears in `src/`, `Cargo.*` or any file you do not own, abort the merge (`git merge --abort`),
      write BLOCKED with the file list in the LOG, and skip A5 and the Rust parts of section 5. Rig work continues.
A5. Rust checks (0.6 cargo rules), in the worktree after the merge:
    - `cargo test --locked rig`, `cargo test --locked animation`, then the full `cargo test --locked` and
      `cargo test --locked --features dev`;
    - `cargo clippy --locked --all-targets -- -D warnings` (it must stay clean even though you changed no Rust:
      it proves the merge is sound);
    - `cargo test --test architecture`.
    - Log each result with its counts.
    - A failure caused by the new bones or clips goes into HANDOFF_M.md with the test name, the assertion and the
      game change it needs. Do not touch `src/`.
    - A failure unrelated to the rig (present on `infra/integration` itself) is logged as "pre-existing" with
      proof: the same test failing on a clean checkout of `b81e876`, which you check by reading CI or reasoning
      from the code, never by editing other worktrees.
A6. LODs (CLAUDE.md "Body LOD"): after every rig re-export the generated LOD set is stale.
    - Run `cargo run -p mesh_lod --release -- sentinel` from the worktree root, then `cargo test -p mesh_lod`
      (it fails while stale), and check the level triangle counts against `assets/config/player_lod.ron`.
    - Also run the material dedupe the perf agent asked for, if it is still needed after `dedupe_glb.py`:
      `cargo run -p mesh_lod --release -- dedupe assets/Rig/export/Sentinel_Rig.glb assets/Rig/export/Sentinel_Rig.glb`
      (in place is safe). Log material and texture counts before and after.
    - Re-run A1's glb checks after any dedupe.
A7. Commit 2 (merge commit, then a separate commit for the LOD regeneration and the test log lines).

=====================================================================
5. PHASE B: POLISH ROUND v7.3 (the visual quality pass)
=====================================================================
Goal: from the GAME camera and the CLOSE camera, at every swept angle and every cycle, a player sees rigid armour
plates sliding over each other, motors turning in their windows, and nothing wrong: no plate punching through
another, no visible holes or dark gaps, no smeared or mosaic textures, no ragged or toothed edges, no torn bands.

B1. Defect list first. From the A2 sheets and zooms, list every visible defect in LOG.md as a table:
    - id, pose range, camera, what is wrong, which objects, measured px;
    - a picture path, and a crop rendered 2x-4x for every defect.
    - Rank them by how visible they are from the GAME camera in the walk / run / sprint cycles: those matter most;
      extreme static poses matter least.
    - Known from round 3 to re-check: crossings between the side band and the cuff along the leg opening (v7.1
      medians 88-142 px); see-through at flex 110 (87 px vs the 50 gate); ragged plate borders; the bake slerp
      error up to 1.50° at half frames (the side plate at high k); anything the k change to 0.85 / 0.5 / 0.1 broke
      at abd 35 or rot ±30.
B2. Fix in order of rank, one defect family at a time. For each:
    - say which defect ids it targets;
    - build it in a NEW script `assets/Rig/scripts/pelvis_v73.py` (or small helper scripts named `pelvis_v73_*.py`)
      that runs on the v7.2 blend headless and is re-runnable from that blend, so the whole v7.3 result can be
      rebuilt from v7.2 with one command;
    - re-run the relevant sweeps, and LOOK.
    - Keep a change only if it improves its target metric and the pictures and breaks no other gate. Otherwise
      revert it and log the numbers.
    Allowed tools:
    - k values or hinge points per plate (k search grids around the current values, steps of 0.05, measured over
      the full sweep ranges and the cycles);
    - a second plate row along a real seam with its own k;
    - hidden inner carves of ≤ 4 mm on the inner sides of plates (never visible from outside at rest; log each);
    - real overlaps or tucks of ≤ 4 mm (as v7.1 did);
    - closing shells, walls, skins and caps using the armour's own materials and maps;
    - Meshy parts or retextures (section 6).
    The plate skins and inner shells keep their full resolution (R8).
B3. Bake error: the half-frame slerp error must drop to ≤ 0.5°. Bake extra keys where the hip moves fast, or bake
    every frame plus half frames only where needed. Check the glb animation size stays reasonable (log the glb size
    before and after; the glb must stay ≤ 200 MB). If it cannot reach 0.5° within the glb size limit, log the
    measured error per clip and leave the live follower note in HANDOFF_M.md.
B4. Re-bake every action, export, dedupe, JSON, golden extract and LODs (A1 and A6 checks again). Run the full
    verification (A2) on v7.3 and add a v7.3 column to the gate table.
B5. Stop rule for polishing: there is no time limit; quality decides. Keep working through the defect list until
    all gates in 7.1 pass and the pictures show nothing wrong. Leave a defect only after THREE genuinely different
    fix approaches, each measured and pictured, have each improved its metric by less than 5 %. Then move to the
    next defect, and come back once at the end with what you learned. When you stop, document what remains with
    numbers and pictures.
B6. Commit 3 (v7.3 build + binaries) and commit 4 (verification pictures, metrics, README, LOG). Only commit 3 may
    contain the binaries.

=====================================================================
5X. INSPECTION AND MEASUREMENT DISCIPLINE (applies to every phase)
=====================================================================
The user wants a STRICT amount of work and detail: heavy crops, heavy zooming, and scripted measurement of
everything. Eyeballing is not enough, and a number alone is not enough. Every claim needs BOTH a script-measured
number and a picture you have opened and looked at.

X1. Zoom ladder. For every defect, every Meshy part and every changed object, render:
    - the full GAME view;
    - the full CLOSE view;
    - crops at 2x, 4x and 8x of the spot, from at least 3 directions (front or back, side, 3/4, plus BELOW for
      anything near the crotch or the leg openings).
    Open each with Read. If a crop is still unclear, render a tighter one. Name the files
    `<defect id>_<pose>_<view>_<zoom>x.jpg` so a reader can find them.
X2. Pose coverage for crops:
    - rest;
    - Hip_Flex -25, 0, 30, 45, 60, 75, 90 and 110;
    - Hip_Abd -15, 15 and 35;
    - Hip_Rot -30 and 30;
    - combined poses flex 60 + abd 20 and flex 90 + rot 20;
    - the frames of the largest crossing and see-through per cycle (found by the sweep scripts, not guessed).
X3. Measure everything with scripts, never by eye. Each metric has a re-runnable script in `assets/Rig/scripts/`,
    and its output goes into a CSV in `metrics/`:
    - crossing px and crossing depth (mm) per object pair;
    - see-through px;
    - grey / untextured px;
    - dark-blob px (luminance below the armour's darkest painted value over a connected area);
    - texture density (texels per metre, each new or changed surface against the armour it sits next to; target
      within ±25 %);
    - UV stretch (the ratio of max to min singular values per face; flag > 2);
    - edge raggedness of plate borders (the angle change between consecutive border edges; count of > 35° turns per
      10 cm);
    - gap width between neighbouring plates (mm, min / median / max per pose);
    - overlap depth of tucks (mm);
    - plate clearance to the cuff and to each other per pose (mm, signed);
    - bone rotation per follower vs the rule (deg error);
    - the bake slerp error at half frames (deg);
    - triangle counts per object;
    - material and texture counts;
    - open / non-manifold edges and flipped normals per new object;
    - rest-pose pixel diff (%);
    - `drum_miss`;
    - glb vertex error (m).
    Extend `pelvis_verify.py` or add `pelvis_v73_measure_*.py`; keep the old metrics comparable (same views, same
    regions, same thresholds) so the v6 → v7.3 table stays fair.
X4. Contact sheets for every sweep and cycle, before / after side by side, with the pose and metric values printed
    on each tile. Look at every sheet tile by tile; for any tile with a non-zero defect metric, render the zoom
    ladder.
X5. Write what you SEE for every picture you rely on, one line each in the LOG ("flex 60, left, 4x side: band edge
    lifts 3 mm off the cuff, dark gap 6 px wide"), next to the measured numbers. If what you see and what you
    measured disagree, investigate until they agree, and fix the script if it was wrong.
X6. Before every commit: a picture audit. Pick 12 random tiles from the latest sheets plus every defect id's worst
    crop, open them all, and confirm the LOG text matches them.
X7. Courses of action: for every defect, write at least two candidate approaches in the LOG before building one,
    with the expected effect. After building, log the measured effect next to the expectation.
X8. Use internal subagents (section 8) for picture review in parallel: give each a batch of sheets and crops and a
    checklist, ask for a defect list with file paths, then verify their top findings yourself.

=====================================================================
6. MESHY RULES
=====================================================================
M1. Credits: the user said on 2026-12-11 that there is NO LIMIT on Meshy generation, and that it should be used
    with the best possible quality. Use it fully: no credit cap and no balance floor.
    - Generate MANY candidates for every part that matters, at the highest settings, and choose by measurement and
      side-by-side renders. Generate at least 3 candidates per new mechanical part (different prompts, reference
      angles or seeds) and at least 2 per retexture.
    - Prefer the most expensive, highest-fidelity option whenever it can look better (highest quality tier,
      highest polycount, PBR, then remesh or decimate to budget yourself).
    - Retry as often as quality needs, but each retry must change the input or the prompt for a written reason.
      Never repeat an identical task.
    - The last logged balance was 2,047. Read the balance endpoint before and after every task and log both.
      If the balance runs out, log it, finish everything else, and list the parts still wanting Meshy work in
      the final report.
    - Use Meshy to RAISE quality wherever a part looks plain, mosaic, smeared, low-detail or not like the armour:
      fills, walls, inner shells, caps, motor housings, bezels, belt back, hip ball. "As much as possible, high
      fidelity" is the user's instruction.
M2. Always the NEWEST model.
    - Before your first call, read https://docs.meshy.ai/en/api/models and https://docs.meshy.ai/en/api/changelog,
      plus the docs of each endpoint you use (text-to-3d, image-to-3d, multi-image-to-3d, retexture, remesh,
      balance).
    - The ledger notes v2 endpoints went GA on 2026-12-02 and v1 stays served until 2027-03-15. Use v2 if the docs
      show it supports what you need; update `pelvis_meshy.py` carefully (renamed fields) and test it on the
      balance call first. Otherwise use v1 and log why.
    - Set `ai_model` to the newest id the API accepts (`latest` if the docs say it maps to the newest; meshy-7.5
      was the newest geometry model on 2026-12-10) and log the model that actually ran, from the task response.
    - Use the highest-fidelity settings: highest quality tier, PBR textures on, texturing enabled.
M3. Choosing the endpoint:
    - RETEXTURE when the shape is right. Send the proxy plus a precise style prompt AND a style reference image
      cropped from your own renders of the Sentinel armour (dark gunmetal, worn edges, red accent lines).
    - IMAGE-TO-3D or MULTI-IMAGE-TO-3D for new mechanical parts, from Blender renders of your blockout (front, side,
      3/4) with the armour texture.
    - TEXT-TO-3D only when no reference image can be made. Its prompt describes shape, size, materials and style
      precisely; never just "a robot".
    - REMESH for cleaner topology or a triangle target.
M4. Every task:
    - poll about every 15 s with a 30-minute timeout, logging progress;
    - on failure, read the error and fix the input;
    - download the results (glb preferred, plus PBR maps) into `rig_R2\meshy\<task_id>\` and import them into a
      TEST collection;
    - INSPECT before use: triangle count, scale, open edges, flipped normals, texture size;
    - render it next to the armour at the GAME and CLOSE cameras plus zoom crops, LOOK, and reject anything off
      style;
    - FIT it: measured scale and spot, decimate or remesh to budget, one bone weight, materials merged into the
      rig's set where possible.
M5. LEDGER.md (append, never rewrite old rows): time, endpoint, API version, model actually run, the full prompt or
    input description, task id, status, credits before and after, result folder, used yes/no and why. Keep each
    task's reference images in `_inspection_pelvis/meshy/<job>/`, plus a before / after render for every part used.

=====================================================================
7. VERIFICATION, PICTURES, COMMITS
=====================================================================
7.1 PASS gates (report each for v6, v7, v7.1, v7.2, v7.3, both legs):
    - G1: armour stretch ≤ 30 % anywhere in the pelvis.
    - G2: GAME crossing ≤ 15 px per pose (summed over views, hip region) for Hip_Flex -25..90, Hip_Abd -15..35 and
      Hip_Rot ±30. If this is still not met, report the median / max per sweep and the clean ranges, and judge
      visually: is the remaining crossing visible to a player from the GAME camera in the cycles? Say yes or no
      with crop pictures.
    - G3: see-through ≤ 50 px at every swept pose, GAME and CLOSE.
    - G4: 0 grey / untextured px, and no glossy black blob or mosaic texture visible (looked at, not just measured).
    - G5: `drum_miss` = 0 at every swept pose.
    - G6: the rest pose matches the v7.2 look except for intended changes (rest diff % reported).
    - G7: the right-pouch crossing stays gone.
    - G8: glb: one skin, ≤ 4 influences, weights summing to 1, vertex error ≤ 1e-6 m, every action with plate and
      motor channels, JSON 0 mismatches, golden re-extracted.
    - G9: Rust: `cargo test` default and dev, clippy clean, architecture guard, `cargo test -p mesh_lod`, or
      documented, pre-existing or HANDOFF-listed failures only.
    - G10: budgets (D7) and the bake error (B3).
7.2 Pictures to keep, in `assets/Rig/_inspection_pelvis/v73/`:
    - `before/` (v7.2) and `after/` (v7.3) matching views;
    - `sheets/`: side-by-side contact sheets per sweep and cycle;
    - `zoom/`: crops of every defect id before / after;
    - `videos/`: GAME and CLOSE mp4s of Loco_Walk, Loco_Run, Loco_Sprint and Crouch, before and after, plus
      `v73_pelvis_demo.mp4` with all cycles and a slow hip sweep at 1/4 speed;
    - `metrics/`: CSVs.
    Pictures are JPEG quality ~85 (not LFS). Videos are H.264 at ≤ 1280x720, each ≤ 15 MB. Keep the total added in
    pictures and videos ≤ 250 MB in the repo. Render as many crops as you need in scratch; commit the ones the LOG
    and README cite, plus the sheets. Move the untracked `_inspection_pelvis/v72/` triptychs into the v7.2 commit only
    if they are useful, else into scratch.
7.3 Commits (on `phase2/rig` only):
    - Small, coherent steps.
    - The `.blend` / `.glb` binaries are committed at most THREE times in this run: commit 1 (v7.2 final), commit 3
      (v7.3) and, only if needed, one fix-up after commit 3. Each binary commit adds about 400 MB of Git LFS data,
      and the branch already holds five copies.
    - Before each commit: `git status`, no stray files, no secrets, `.gitattributes` covers every new binary type.
    - Each message says what changed and the key numbers, and ends with the line
      `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
    - Never `--no-verify`, never amend, never push.
7.4 Docs:
    - add "v7.2 verification" and "v7.3 pelvis (2026-12-11)" sections to `assets/Rig/README.md` in the v7.1 style
      (what changed, the rules, the gate table, the clean ranges);
    - keep LOG.md current after every step with measured numbers;
    - update HANDOFF_M.md for the game side: the bone list, the final k values and hinge points, the JSON keys,
      what `follow.rs` must compute live (plate followers and the motor counter-spin, in `RigStage::Followers`
      next to the knee link), and every Rust test failure with its needed change;
    - update `tools/part-viewer/leg_rig.html` so posing by hand applies the final rule and spins the rotor, and keep
      its `__selfTest()` passing (run headless if you can, else document how).
7.5 Copy this BRIEF into the first commit as `docs/agent_runs/2026-12-11_rig_R/BRIEF.md` (it is already at that
    path), and keep a `docs/agent_runs/2026-12-11_rig_R/STATUS.md` of at most 25 lines (done / current / next /
    blockers), updated after every phase.

=====================================================================
8. INTERNAL SUBAGENTS (allowed, under these rules)
=====================================================================
You may spawn subagents with the Agent tool to go faster, but you stay responsible for every result.
- Good uses:
  - read-only research (the Meshy docs and changelog, the Bevy rig code, the old LOG);
  - reviewing a batch of rendered sheets and zoom crops and returning a defect list with picture paths;
  - writing a NEW helper script in its own new file from a precise spec;
  - checking a glb or JSON against the scene.
- Every subagent brief is self-contained: paths, exact task, what to return, and these limits:
  - no commits;
  - no edits to `Sentinel_Rig.blend`, the glbs, the leg JSONs, LOG.md, README or HANDOFF;
  - no Meshy calls, and never the API key;
  - no cargo;
  - no live-Blender saves;
  - no files outside the worktree and your scratch;
  - at most one headless Blender process per subagent, and only when you have checked that the section 0 machine limits allow it.
- Never run two subagents that write the same file. Re-check a subagent's claims yourself: look at at least the
  three most important pictures it cites before acting on its report.

=====================================================================
9. ORDER OF WORK AND FINAL REPORT
=====================================================================
Order:
1. Read (section 1).
2. Phase A: A1 → A7.
3. Phase B: B1 → B6.
4. Docs.
5. Final report.

Update STATUS.md after each. If the session is about to run long, commit what is green first: uncommitted work is
lost if a session ends; that is exactly how the last round lost its final steps.

FINAL REPORT (your last message, plain text, ≤ 60 lines):
- commits (hash + one line each);
- the path taken in A1 (was the dead agent's chain complete?);
- the merge result and every cargo result with counts;
- the gate table G1-G10 for v7.2 and v7.3 with numbers, PASS / FAIL, and clean ranges;
- the defects fixed and the defects left (with ids);
- Meshy tasks run, the model that actually ran, and credits before / after;
- the paths of the 6 most telling before / after pictures and the demo video;
- disk free at the end;
- anything left undone or BLOCKED, with the reason.
