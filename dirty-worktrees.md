# DIRTY WORKTREES — PRESERVATION INVENTORY v1 (2026-12-01)

Directive: OPERATION PRAXIS × JANITOR §8/§10/§11/§13. Source set:
the 64 repositories with `dirty_state` > 0 in `janitor-inventory.jsonl`,
each re-inspected live with read-only git (`--no-optional-locks`,
status/log/remote only — no commits, stashes, bundles, or copies made).

## Classification rule (applied mechanically)

- **UNIQUE** — loss of this tree loses work that exists nowhere else:
  any untracked files, OR no remote, OR no upstream configured for the
  current branch, OR unpushed commits (ahead > 0).
- **RECOVERABLE** — no untracked files, a remote and upstream exist,
  and HEAD is fully pushed; the remaining dirt is modifications to
  tracked files whose committed baseline is on the remote. (The edits
  themselves are still uncommitted — RECOVERABLE grades the baseline,
  not the edits.)
- **UNKNOWN** — git inspection failed or timed out.

## Totals (denominator: 64 dirty repos of 170 inventoried)

- UNIQUE: **58 / 64**
- RECOVERABLE: **6 / 64**
- UNKNOWN: **0 / 64**
- Dirty entries across all 64: 13390 (of which untracked: 10893)
- UNIQUE trees hold 13330 dirty entries, 10893 of them untracked files.

Counts use `git status --porcelain -uall` (untracked files counted
individually, not as collapsed directories), so they can exceed the
inventory's snapshot counts. polymath-factory's status takes ~3 min
(673 entries; first pass timed out at 60 s and was re-run to
completion — it is classified, not UNKNOWN).

## UNIQUE (58)

| Repo | Dirty | Staged | Modified | Untracked | Remote | Last commit | Why |
|---|---:|---:|---:|---:|---|---|---|
| /home/hatch/workspace/organelle/factory | 5332 | 0 | 2 | 5330 | origin | 2026-11-24T12:27:56+00:00 | 5330 untracked; 16 unpushed commit(s) |
| /home/hatch/workspace/civic-os | 3267 | 0 | 0 | 3267 | none | 2026-11-26T00:53:49+00:00 | 3267 untracked; no remote |
| /home/hatch/workspace/sitg | 1294 | 0 | 1294 | 0 | origin | 2026-11-23T20:23:40+00:00 | no upstream configured |
| /home/hatch/workspace/manualforge | 748 | 0 | 2 | 746 | origin | 2026-11-18T22:34:16+00:00 | 746 untracked; 1 unpushed commit(s) |
| /home/hatch/workspace/polymath-factory | 673 | 350 | 9 | 323 | none | 2026-11-29T14:01:29+00:00 | no upstream configured on master (header '## master'); untracked present |
| /home/hatch/workspace/bench-amem/project | 505 | 0 | 0 | 505 | none | UNKNOWN | 505 untracked; no remote |
| /home/hatch/workspace/skidzontheblock | 190 | 0 | 186 | 4 | none | 2026-11-26T23:47:41+00:00 | 4 untracked; no remote |
| /home/hatch/workspace/cutecity-git/lucidota | 147 | 78 | 9 | 69 | origin | 2026-11-18T21:29:00+00:00 | 69 untracked; 2 unpushed commit(s) |
| /home/hatch/workspace/cutecity | 118 | 23 | 2 | 93 | origin | 2026-11-20T09:35:41+00:00 | 93 untracked; 1 unpushed commit(s) |
| /home/hatch/workspace/civic-f18-export | 99 | 99 | 0 | 0 | none | 2026-11-24T12:49:48+00:00 | no remote |
| /home/hatch/workspace/civic-consolidation60-scratch/organelles | 93 | 0 | 42 | 51 | origin | 2026-11-29T10:17:06+00:00 | 51 untracked; no upstream configured |
| /home/hatch/workspace/organelles | 93 | 0 | 42 | 51 | origin | 2026-11-29T10:17:06+00:00 | 51 untracked; no upstream configured |
| /home/hatch/workspace/civic-consolidation60-scratch/export | 85 | 0 | 1 | 84 | none | 2026-11-24T12:42:45+00:00 | 84 untracked; no remote |
| /home/hatch/workspace/exchange | 54 | 0 | 13 | 41 | origin | 2026-11-28T05:48:01+00:00 | 41 untracked; no upstream configured |
| /home/hatch/workspace/ingest-etl-chimney10x-e3 | 42 | 0 | 39 | 3 | origin | 2026-11-20T07:40:43+00:00 | 3 untracked; no upstream configured |
| /home/hatch/workspace/cleo-iris-art | 41 | 0 | 4 | 37 | none | 2026-11-25T22:57:20+00:00 | 37 untracked; no remote |
| /home/hatch/workspace/ingest-etl-chimney10x-e4 | 39 | 0 | 39 | 0 | origin | 2026-11-20T09:46:54+00:00 | no upstream configured |
| /home/hatch/workspace/remote-repos/doggystyle | 38 | 0 | 1 | 37 | origin | 2026-11-25T13:06:56+00:00 | 37 untracked; 4 unpushed commit(s) |
| /home/hatch/workspace/ingest-etl-chimney10x | 36 | 0 | 36 | 0 | origin | 2026-11-25T21:59:30+00:00 | no upstream configured |
| /home/hatch/workspace/memory-system | 36 | 0 | 5 | 31 | none | 2026-11-27T21:53:55+00:00 | 31 untracked; no remote |
| /home/hatch/workspace/ingest-etl-chimney10x-e10 | 35 | 0 | 35 | 0 | origin | 2026-11-20T07:38:45+00:00 | no upstream configured |
| /home/hatch/workspace/ingest-etl-chimney10x-e8 | 35 | 0 | 35 | 0 | origin | 2026-11-20T08:27:36+00:00 | no upstream configured |
| /home/hatch/workspace/cutecity-worker | 34 | 0 | 4 | 30 | none | 2026-11-23T20:26:55+00:00 | 30 untracked; no remote |
| /home/hatch/workspace/remote-migrations/doggystyle | 29 | 0 | 0 | 29 | origin | 2026-10-11T05:11:56+00:00 | 29 untracked; 1 unpushed commit(s) |
| /home/hatch/workspace/free-stack | 23 | 0 | 12 | 11 | origin | 2026-11-27T23:13:12+00:00 | 11 untracked; 3 unpushed commit(s) |
| /home/hatch/workspace/proof-ledger/rs | 16 | 0 | 14 | 2 | origin | 2026-11-29T10:04:28+00:00 | 2 untracked; 6 unpushed commit(s) |
| /home/hatch/workspace/compute | 15 | 0 | 12 | 3 | origin | 2026-11-23T20:20:16+00:00 | 3 untracked; 3 unpushed commit(s) |
| /home/hatch/workspace/pipe-wave-work/proof-ledger | 15 | 0 | 4 | 11 | origin | 2026-11-25T14:09:22+00:00 | 11 untracked; 9 unpushed commit(s) |
| /home/hatch/workspace/proof-ledger | 15 | 0 | 4 | 11 | origin | 2026-11-25T14:09:22+00:00 | 11 untracked; 9 unpushed commit(s) |
| /home/hatch/workspace/proof-ledger-1795769751 | 15 | 0 | 4 | 11 | origin | 2026-11-25T14:09:22+00:00 | 11 untracked; no upstream configured |
| /home/hatch/workspace/skidz-deploy-scratch/proof-ledger | 15 | 0 | 4 | 11 | origin | 2026-11-25T14:09:22+00:00 | 11 untracked; 9 unpushed commit(s) |
| /home/hatch/workspace/cancan-broads | 14 | 0 | 3 | 11 | none | 2026-11-23T20:27:26+00:00 | 11 untracked; no remote |
| /home/hatch/workspace/proof-ledger-1795738370 | 13 | 0 | 3 | 10 | origin | 2026-11-25T14:09:22+00:00 | 10 untracked; no upstream configured |
| /home/hatch/workspace/proof-ledger-1795740924 | 13 | 0 | 3 | 10 | origin | 2026-11-25T14:09:22+00:00 | 10 untracked; no upstream configured |
| /home/hatch/workspace/proof-ledger-1795747900 | 13 | 0 | 3 | 10 | origin | 2026-11-25T14:09:22+00:00 | 10 untracked; no upstream configured |
| /home/hatch/workspace/proof-ledger-1795758840 | 13 | 0 | 3 | 10 | origin | 2026-11-25T14:09:22+00:00 | 10 untracked; no upstream configured |
| /home/hatch/workspace/eventd | 12 | 0 | 5 | 7 | none | 2026-11-23T20:27:52+00:00 | 7 untracked; no remote |
| /home/hatch/workspace/indy-reads | 9 | 0 | 1 | 8 | origin | 2026-11-27T07:27:42+00:00 | 8 untracked; no upstream configured |
| /home/hatch/workspace/capability-registry | 8 | 0 | 2 | 6 | none | 2026-11-28T06:02:46+00:00 | 6 untracked; no remote |
| /home/hatch/workspace/civic-os-wt-f7 | 8 | 0 | 8 | 0 | none | 2026-11-24T10:49:08+00:00 | no remote |
| /home/hatch/workspace/kernel-bench | 7 | 0 | 4 | 3 | none | 2026-11-29T13:08:13+00:00 | 3 untracked; no remote |
| /home/hatch/workspace/eval/trufflepig | 6 | 0 | 6 | 0 | origin | 2026-10-11T11:56:07+00:00 | 2 unpushed commit(s) |
| /home/hatch/workspace/safe-free-live | 6 | 0 | 0 | 6 | none | 2026-11-23T20:26:55+00:00 | 6 untracked; no remote |
| /home/hatch/workspace/bin | 5 | 0 | 1 | 4 | origin | 2026-11-23T20:19:45+00:00 | 4 untracked; 3 unpushed commit(s) |
| /home/hatch/workspace/cutecity-auth-fix | 5 | 0 | 1 | 4 | none | 2026-11-23T20:26:55+00:00 | 4 untracked; no remote |
| /home/hatch/workspace/tentacle-corp | 3 | 0 | 3 | 0 | none | 2026-11-27T06:50:22+00:00 | no remote |
| /home/hatch/workspace/wreck | 3 | 0 | 0 | 3 | origin | 2026-11-29T09:29:41+00:00 | 3 untracked; no upstream configured |
| /home/hatch/workspace/canon | 2 | 0 | 2 | 0 | origin | 2026-11-18T22:34:16+00:00 | 1 unpushed commit(s) |
| /home/hatch/workspace/full-take | 2 | 0 | 0 | 2 | none | 2026-11-23T20:26:36+00:00 | 2 untracked; no remote |
| /home/hatch/workspace/gis | 2 | 0 | 0 | 2 | origin | 2026-11-18T15:31:24-07:00 | 2 untracked |
| /home/hatch/workspace/ingest-etl | 2 | 0 | 1 | 1 | origin | 2026-11-24T08:26:15+00:00 | 1 untracked; no upstream configured |
| /home/hatch/.cargo/advisory-db | 1 | 0 | 0 | 1 | origin | 2026-11-19T17:35:07+01:00 | 1 untracked; no upstream configured |
| /home/hatch/eval-repos/lucidota-proof-ledger-rs | 1 | 0 | 0 | 1 | origin | 2026-10-08T22:35:05-07:00 | 1 untracked |
| /home/hatch/workspace/civic-consolidation60-scratch/lockdiff | 1 | 0 | 1 | 0 | none | 2026-11-24T12:42:45+00:00 | no remote |
| /home/hatch/workspace/lanectl | 1 | 0 | 1 | 0 | origin | 2026-11-23T20:19:10+00:00 | 1 unpushed commit(s) |
| /home/hatch/workspace/luci2ota-build/nim-audit | 1 | 0 | 0 | 1 | none | 2026-11-30T08:28:23+00:00 | 1 untracked; no remote |
| /home/hatch/workspace/skidz-bundle12-scratch/v11tree | 1 | 0 | 0 | 1 | none | 2026-11-23T20:44:42+00:00 | 1 untracked; no remote |
| /home/hatch/workspace/verifier-organelles | 1 | 0 | 0 | 1 | none | 2026-11-25T01:29:08+00:00 | 1 untracked; no remote |

## RECOVERABLE (6)

| Repo | Dirty | Staged | Modified | Untracked | Remote | Last commit | Why |
|---|---:|---:|---:|---:|---|---|---|
| /home/hatch/workspace/ci-fix/wreck-gh | 54 | 54 | 0 | 0 | origin | 2026-11-21T06:57:12-06:00 | no untracked; remote+upstream present; HEAD fully pushed |
| /home/hatch/eval/noter | 2 | 0 | 2 | 0 | origin | 2026-10-09T04:15:37+00:00 | no untracked; remote+upstream present; HEAD fully pushed |
| /home/hatch/.eval/lucidota-wreck | 1 | 0 | 1 | 0 | origin | 2026-10-09T04:16:19+00:00 | no untracked; remote+upstream present; HEAD fully pushed |
| /home/hatch/workspace/batch-compile | 1 | 0 | 1 | 0 | origin | 2026-10-10T23:32:57+00:00 | no untracked; remote+upstream present; HEAD fully pushed |
| /home/hatch/workspace/krampus-express | 1 | 0 | 1 | 0 | origin | 2026-10-11T05:11:48+00:00 | no untracked; remote+upstream present; HEAD fully pushed |
| /home/hatch/workspace/security/cute-e2ee | 1 | 0 | 1 | 0 | origin | 2026-10-11T12:17:56-07:00 | no untracked; remote+upstream present; HEAD fully pushed |

## Honest limits

- Point-in-time: dirty state changes as agents work; counts were true
  at inspection (2026-12-01 ~11:36–11:42 UTC) and decay immediately.
- 'Remote exists' is not 'remote is reachable / copy is current' — no
  network fetch was performed (read-only, local-only lane). RECOVERABLE
  rests on git's local remote-tracking refs, which can be stale.
- Untracked counts include anything not gitignored; some untracked
  files may be build output that happens not to be ignored. The class
  rule deliberately does not guess which — §12: unknown provenance is
  a preservation condition.
- This is an inventory only. Preservation action (snapshotting the 58
  UNIQUE trees) is JANITOR §10/§13 work and was NOT performed here.
