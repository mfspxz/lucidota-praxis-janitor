# RESOURCE BASELINE — JANITOR v1 (measured 2026-12-01)

Directive: OPERATION PRAXIS × JANITOR, §8/§9 + Delivery Order step 1.
Method: native measurement only (`df`, `free`, `du`, `git`). No thresholds are
set by this document — §9 forbids arbitrary fixed free-space thresholds; this
baseline records the raw numbers a time series and exhaustion model need.

## Filesystem (ground truth = `df`; `du` overcounts on this btrfs volume)

| Sample | Timestamp (UTC) | Total | Used | Available | Use% |
|---|---|---:|---:|---:|---:|
| 1 | 2026-12-01T11:24:10Z | 250G | 152G | 98G | 61% |
| 2 | 2026-12-01T11:33:34Z | 268,417,609,728 B | 162,504,802,304 B | 104,227,340,288 B | 61% |

- Filesystem type: **btrfs** (copy-on-write; shared extents/reflinks mean
  per-file logical sizes sum well above physical use — the inventory's nested
  logical sum is 553 GB against 162.5 GB physically used; never plan from the
  logical sum).
- Inodes: `df -i` reports 0/0/0 — btrfs allocates inodes dynamically, so
  inode exhaustion is not observable through `df -i` on this volume; metadata
  pressure (§18.3) needs btrfs-specific instrumentation. Status: UNKNOWN
  beyond that.
- Delta sample 1 → sample 2: elapsed 564 s; net change is indistinguishable
  from sample 1's GiB rounding (152G ≈ sample 2's 151.3 GiB). **No growth
  rate can be derived from these two points.** Time-to-exhaustion modelling
  (§9) requires a byte-exact time series sampled over days, including build
  peaks; samples 1–2 are the first two points of that series, and future
  samples must be taken with `df -B1`, not `df -h`. Concurrent activity
  during this window (a separate authorized disk-offload lane and Sun Eater
  builds) also moves the number in both directions — a series must be read
  alongside the operations log, not alone.

## Memory / swap (2026-12-01T11:33:34Z)

- RAM: 7,934 MB total, 6,543 MB used, 1,390 MB available.
- Swap: 1,023 MB total, 301 MB used at sample 2 (443 MB at sample 1) — swap
  is in active use; memory pressure is real on this box and belongs in the
  §9 admission model alongside storage.

## Inventory v1 (companion file: `janitor-inventory.jsonl`)

- 27,425 records, 27,425 unique paths: every top-level unit under `~/`,
  every unit at depth ≤2 under `~/workspace`, plus every git repository
  found at depth ≤3.
- Kinds: unknown 25,836 · source 1,342 · log 122 · database 108 ·
  build-artifact 10 · cache 3 · generated 3 · upstream 1 · evidence 1
  (the ledger directory).
- Preservation: REQUIRED 27,412 · REPRODUCIBLE 13 (only units with positive
  evidence of reproducibility: cargo `target/` trees with fingerprint/deps
  structure, and the `.cache` / `.cargo` / `.rustup` caches). Everything
  unclassifiable is kind=unknown, preservation=REQUIRED, per §8 — unknown
  provenance is a preservation condition, not a deletion condition. The
  25,836 unknown records are mostly individual files and agent-session
  subdirectories at depth 2; classifying them is JANITOR's continuing work,
  not a cleanup list.
- Git: 170 repositories inventoried; 64 have uncommitted changes
  (dirty_state = porcelain line count > 0). Uncommitted source is a
  first-class asset (§10/§13): those 64 trees are preservation priorities,
  and their dirty counts are recorded per-repo in the inventory.

## Top growth suspects (physical ranking by top-level unit, logical `du`)

| Logical size | Kind | Unit |
|---:|---|---|
| 43.37 GB | source | ~/workspace/OPERATION-LOUISIANA |
| 42.38 GB | unknown | ~/workspace/factory-takeover-2026-11-24 |
| 19.82 GB | source | ~/workspace/restored |
| 9.00 GB | unknown | ~/workspace/full-send |
| 6.90 GB | unknown | ~/workspace/nura-tb300fu |
| 6.48 GB | unknown | ~/agents |
| 6.22 GB | database | ~/workspace/hypertimeline-restored |
| 4.89 GB | unknown | ~/workspace/drive-restoration |
| 4.59 GB | unknown | ~/.lmstudio |
| 4.41 GB | source | ~/workspace/gemini-haul |

Logical sizes overcount physical use on btrfs (shared extents); treat this
as a ranking, not a budget. The dominant pattern is whole-tree duplication
(restored / factory-takeover / drive-restoration / github-repo-copy) and
build output inside source trees — §11's duplication and amplification
problem, measurable per-tree from the inventory's depth-2 records.

## Existing capabilities for JANITOR functions (§19 step 2 — discovery)

From `~/workspace/capability-registry/registry.jsonl` (281 records; grades
are the registry `ladder` values, last verified 2026-12-01) plus estate
machinery the registry references:

| JANITOR function | Existing capability | Registry ID | Grade |
|---|---|---|---|
| Eventing / supervision | eventd event bus daemon (file/ledger/interval watches, restart.sh supervisor, incl. `check-disk-free.sh`) | 7728e30041c3 | INTEGRATION-VERIFIED |
| Resource governance (partial) | oom_resource_governor (eventd backup snapshot, shell) | 9d4078d1d06c | IMPLEMENTED |
| Append-only operator ledger | ~/ledger via ledger.py (append-only, attributed, 10 GB guardrail) | — (estate machinery, not a registry organelle) | UNKNOWN |
| Durable receipt log | ORL1 durable receipt log (fsync-before-id, torn-tail repair, anchor rewind detection) | 893c2a4cee2e | TEST-VERIFIED |
| Ledger append + repair | PL ledger append (flock + fsync, unkeyed chain) | b71e6a4d12ff | INTEGRATION-VERIFIED |
| Ledger torn-append healing | ledger-repair (torn-append/interleave healing, concurrency tests) | b2633392a246 | TEST-VERIFIED |
| Log integrity + sealing | Hash-chained append-only log integrity + snapshot sealing + receipt binding (compute) | 274aec099f4b | INTEGRATION-VERIFIED |
| Signed evidence envelopes | PL envelope signing (lucidota-receipt/1, HMAC-SHA256) | dcec8890e471 | TEST-VERIFIED |
| Evidence protocol CLI | Proof Ledger PL-1 CLI (claim/assert/verify/audit/export, wsign sealing) | c75a86611857 | TEST-VERIFIED |
| Effect durability | DurableEffectLog (reserve-before-effect, fsync'd) | 4f21480850bf | INTEGRATION-VERIFIED |
| Leases / fencing (for lifecycle ops) | Lease queue — CAS claim, content-derived fencing token, SQLite store | c98004e5f636 | TEST-VERIFIED |
| Content-addressed storage | Content-addressed artifact cache for deterministic units (compute/pipeline) | be283adca3d7 | IMPLEMENTED |
| Immutable raw store | Mneme spine (content-hash raw store + ternary assertion graph) | 1431134474ed | IMPLEMENTED |
| Crash recovery | Crash recovery procedures for chained logs, dispatches, budget locks | 1131752016e5 | TEST-VERIFIED |
| Audit handoff | Audit handoff (honestly unsigned) | 593cd012618b | TEST-VERIFIED |
| Capability inventory query | capability_index_retrieval (capreg-serve) | 42547f18bd51 | INTEGRATION-VERIFIED |
| Heartbeat ingest | Heartbeat Merkle ingest + CoT event router | 0255af148ed5 | TEST-VERIFIED |

Contradiction on record: registry entry ae17564af8d8 ("PL signed checkpoints
— DO NOT EXIST", SPECIFIED) predates Sun Eater Priority 4, which implemented
and adversarially proved authenticated PL checkpoints in scratch on
2026-12-01 (P4-CHECKPOINTS-RECEIPT.md). The registry entry is stale;
reconciliation is owed at the next registry touch — neither record was
altered by this lane.

### Gaps JANITOR must still build

1. **The inventory itself as a living service** — v1 is a one-shot snapshot;
   §8 requires continuous inventory with incremental maintenance and
   periodic reconciliation, plus classification of the 25,836 unknown
   records. No existing capability does estate-wide file inventory.
2. **Resource time series + exhaustion prediction** (§9) — eventd has a
   disk-free check and an OOM governor script, but there is no measured
   series, no growth model, no admission/reservation machinery.
3. **Continuous development-record capture** (§10) — transcripts, tool
   calls, terminal I/O and diffs are captured piecemeal (ledger, PL,
   chat exports by cron); there is no unified sequenced capture with gap
   detection, and no exercised restoration.
4. **Offsite replication with independent verification** (§10/§13) —
   Drive is connected and an authorized offload is in progress under a
   separate operator order, but there is no standing incremental
   replication + restore-exercise loop. Backed-up ≠ recoverable until a
   restore is demonstrated.
5. **Build-artifact lifecycle** (§11) — a CAS artifact cache exists
   (IMPLEMENTED, untested per registry) but nothing registers scratch
   spaces, attributes target-dir duplication, or measures build
   amplification across the estate.
6. **Canonical-source preservation** (§13) — 64 dirty repos are now
   inventoried; no capability yet snapshots dirty worktrees incrementally
   or demonstrates their restoration.

## Addendum — Time series started (2026-12-01, §19 step 3 foundation)

The byte-exact series now lives in `resource-series.jsonl`, appended by
`sample-resources.sh` (deterministic: `df -B1`, `free -b`, `/proc/loadavg`;
fields: ts_utc, fs_total, fs_used, fs_avail, ram_total, ram_avail,
swap_used, load1). The two samples in the table above predate the series
file; from here on the series file is canonical.

First three points (all 2026-12-01 UTC):

| # | Time | fs_used (B) | fs_avail (B) | RAM avail (B) | Swap used (B) | Load1 |
|---|---|---:|---:|---:|---:|---:|
| 1 | 11:35:06Z | 162,504,925,184 | 104,227,201,024 | 1,820,987,392 | 348,934,144 | 2.54 |
| 2 | 11:36:41Z | 162,506,711,040 | 104,225,382,400 | 1,421,250,560 | 338,833,408 | 2.72 |
| 3 | 11:41:54Z | 162,586,763,264 | 104,147,312,640 | 1,737,994,240 | 427,646,976 | 2.63 |

**What can be inferred:** current headroom at sample time (≈104.1 GB
available), that swap use is persistent and variable (339–428 MB across
7 minutes), and that RAM availability swings by ~400 MB on minute
timescales — memory, not disk, is the fast-moving constraint on this box.

**What cannot be inferred:** any growth rate, and therefore any
time-to-exhaustion. Net fs_used change over the 408 s window is
+81,838,080 B, but the two sub-intervals disagree by more than 10×
(+1.8 MB in 95 s, then +80.1 MB in 313 s — the second interval includes
this lane's own writes and concurrent estate activity). A linear
extrapolation from these points would be fabrication, and none is
offered. Growth here is event-driven (builds, offload waves, restores),
not a steady leak; a defensible exhaustion model needs the series read
alongside the operations log over days, including build peaks, exactly
as §9 requires.

**Cadence proposal (NOT installed — scheduling needs the operator's
word):** run `sample-resources.sh` every 15 minutes via eventd's
interval watch (eventd already hosts a disk-free check; this replaces
threshold-watching with series collection, it does not add a new
daemon). Rationale: 15 min resolves build/offload events (which move
the disk by GB in minutes) without aliasing them into phantom "growth",
yields 96 points/day so a 7-day window gives a median daily delta with
real spread, and costs one small exec per interval. Add one sample
immediately before and after every admitted heavy workload (build,
offload, restore) so event deltas are attributable. Time-to-exhaustion
should be reported only once ≥7 days of series exist, as a range over
observed daily deltas — never as a single date, and never as a fixed
free-space threshold (§9).
