# Agent runs

Briefs, designs and logs of the subagents that built parts of this project (copied from their
scratch folders so they survive temp clean-ups). Each folder: `BRIEF.md` (the task as given),
`DESIGN.md` (if the agent wrote one before coding), `LOG.md` (every step with measured numbers).

| Folder | Task | Result |
|---|---|---|
| `2026-12-02_shoulder_pitch` | Cut both shoulders along the drawn line, pitch bones | `assets/Rig/Sentinel_Rig_ShoulderPitch.blend` |
| `2026-12-02_shoulder_v2` | Yaw bones, ball/socket, split shoulder plates | `assets/Rig/Sentinel_Rig_ShoulderBall_v2.blend` (not clean in motion yet) |
| `2026-12-02_frontend_handoff` | Boot loading -> title moment -> cinematic -> lobby | `src/scene/ui/frontend/`, `assets/config/frontend.ron` |
| `2026-12-02_visor_mask` | Only the visor eye slits glow | `tools/visor_mask/`, `assets/Body/textures/Image_0_visor_mask.png` |
| `2026-12-02_hands` | Elbow, twist, wrist, fingers, thumb per arm (`COORD.md` = left -> right notes) | `assets/Rig/Sentinel_Rig_Arms_v3.blend`; right arm still in progress (`right/LOG_in_progress.md` is a snapshot) |
