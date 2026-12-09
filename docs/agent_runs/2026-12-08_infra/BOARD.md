# Infra run 2026-12-08: coordination board

Three agents build the non-gameplay foundations in parallel, each on its own git branch in its own worktree.
This folder is the ONLY place they share while working. It lives in the main checkout (branch `infra/integration`)
and is read and written by absolute path:

`C:\Users\Tonyt\Documents\GitHub\Bevy game\docs\agent_runs\2026-12-08_infra\`

| Agent | Name | Branch | Worktree (work ONLY here) | Status file (only this agent writes it) |
|---|---|---|---|---|
| A | Foundation | `infra/foundation` | `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\foundation` | `STATUS_A.md` |
| B | World and persistence | `infra/world` | `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\world` | `STATUS_B.md` |
| C | Sentinel in the game | `infra/sentinel` | `C:\Users\Tonyt\Documents\GitHub\Bevy game-worktrees\sentinel` | `STATUS_C.md` |
| COORD | Main session (merges, final pass, talks to the user) | `infra/integration` | `C:\Users\Tonyt\Documents\GitHub\Bevy game` | this file, `CONTRACTS.md` |

All three branches start at commit `f1d4de2` (camera system + rig cleanup + the shared contracts commit).

## Files in this folder

| File | Who writes | How |
|---|---|---|
| `BOARD.md` | COORD only | This overview. Read it first. |
| `CONTRACTS.md` | COORD only (agents propose changes in `MESSAGES.md`) | The frozen interfaces between the agents. Code against them exactly. |
| `MESSAGES.md` | everyone, APPEND ONLY | One line per message, format below. Never edit or delete an existing line. |
| `STATUS_A.md` / `STATUS_B.md` / `STATUS_C.md` | only the owning agent, overwrite whole file | Current work item, done list, next items, blockers, last verified gates. |
| `locks/` | everyone, by protocol | `mkdir`-based locks for heavy runs (see below). |

## Message format (MESSAGES.md)

Append with a single shell command so writes never interleave, for example (Git Bash):

```
printf '%s\n' "- [$(date '+%Y-%m-%d %H:%M')] B -> C | QUESTION | Does PlayerPlaced fire before or after the first physics step?" >> "/c/Users/Tonyt/Documents/GitHub/Bevy game/docs/agent_runs/2026-12-08_infra/MESSAGES.md"
```

`- [time] FROM -> TO | TAG | text` where TO is `A`, `B`, `C`, `ALL` or `COORD`, and TAG is one of:
`HEADS-UP` (I am about to touch something you may care about), `QUESTION`, `ANSWER` (quote the question's time),
`CONTRACT-PROPOSAL` (want to change a contract: say what and why), `ACK` / `NACK` (reply to a proposal),
`BLOCKED` (what, why, what you do instead), `DONE` (a work item finished, with its commit hash),
`RUN-START` / `RUN-END` (optional note next to a lock).

## Rhythm (every agent)

1. At start: read `BOARD.md`, `CONTRACTS.md`, all of `MESSAGES.md`, the other two `STATUS_*.md`; write your `STATUS_*.md`.
2. Before starting each work item and after every long build or test run (at least every ~45 minutes of work):
   read `MESSAGES.md` from where you last read and both other status files. Answer every message addressed to
   you or `ALL` before continuing.
3. After finishing each work item: commit on your branch, overwrite your `STATUS_*.md`, append a `DONE` line.
4. Nobody waits idle for an answer: if a question is not answered by your next check, keep coding against the
   frozen contract and note the open question in your status file.

## Contract changes

Contracts in `CONTRACTS.md` are frozen. To change one, append a `CONTRACT-PROPOSAL`. It takes effect only after
every affected agent appends an `ACK`; COORD then records it in `CONTRACTS.md`. Until then code against the
frozen version. Never change a shared type unilaterally.

## Heavy-run locks (machine: 16 GB RAM, disk around 29 GB free)

- Cargo builds: all three agents share ONE build folder: `CARGO_TARGET_DIR=C:\Users\Tonyt\Documents\GitHub\Bevy game\target`.
  Cargo locks it itself, so builds take turns ("Blocking waiting for file lock" is normal, just wait).
  Always `CARGO_BUILD_JOBS=4`. Never `cargo clean`. Never kill a cargo / rustc / game process you did not start.
- Running the game (any `cargo run`, any capture run) or Blender: take the lock first, atomically:
  `mkdir "/c/Users/Tonyt/Documents/GitHub/Bevy game/docs/agent_runs/2026-12-08_infra/locks/game"`.
  If `mkdir` fails the lock is held: do other work and retry later. Release with `rmdir` the moment the run ends,
  also when it fails. Never hold it longer than 20 minutes. Inside the lock dir write a file `owner.txt` with
  `<agent> <time> <what>`. A lock older than 45 minutes whose owner wrote no `RUN-END` may be broken; append a
  `HEADS-UP` to ALL before removing it.
- Disk floor: check `df -h /c` before every build. Under 8 GB free: append `BLOCKED` to COORD, delete only
  `C:\Users\Tonyt\Documents\GitHub\Bevy game\target\debug\incremental` (re-creatable), and nothing else.

## End of the run (COORD)

1. Merge `infra/world`, then `infra/sentinel`, then `infra/foundation` into `infra/integration`; fix conflicts.
2. Send agent A its final pass (listed at the bottom of `CONTRACTS.md`).
3. Full check: clippy and tests for default and `--features dev`, one game run with captures, the perf harness.
4. Report to the user. Nothing is pushed and `main` is not touched without the user's go.
