# CONTEXT ENVELOPE — SCHEMA v1 (design document, not an implementation)

Directive: OPERATION PRAXIS × JANITOR §4 (the 20 resolved items) + §5
(contextual resolution chain TASK → REPOSITORY → WORKTREE → LANGUAGE →
PARADIGM → ARCHITECTURE → CAPABILITY → INTERFACE → DEPENDENCY → DOMAIN →
ENVIRONMENT). This document defines the envelope **as data**: for each of
the 20 items — source of truth, resolution method, invalidation trigger,
and the behaviour when the item cannot be resolved.

Lane note on item naming: the 20 rows below follow the lane brief's
enumeration (task, repo, worktree, language+version, paradigm,
architecture, capability+version, interface contract, dependencies,
domain, environment, applicable standards, known failure modes,
verification requirements, resource constraints, authority limits,
preservation requirements, external-resource policy, escalation
conditions, unknowns). They cover the same ground as directive §4's list;
where §4 names an item the brief folds into another row (e.g. §4.5
concurrent work → row 3 + row 19; §4.13/§4.14 documentation → rows 8 + 12),
the mapping is noted in the row.

## Envelope record shape (schema)

```json
{
  "envelope_id": "sha256 of canonical JSON of {task_id, repo_path, head_rev, resolved_at}",
  "task_id": "<operator/agent task identifier>",
  "resolved_at": "<UTC ISO-8601>",
  "resolver": "<deterministic resolver id + version>",
  "items": {
    "<item_key>": {
      "value": "<resolved value, or null>",
      "status": "RESOLVED | UNKNOWN | STALE",
      "source": "<file/index/registry the value came from>",
      "source_revision": "<hash/rev/mtime the value was read at>",
      "resolved_by": "lookup | command | inference:<model>",
      "invalidates_on": "<trigger>"
    }
  },
  "on_unknown_policy": "per-item, see table",
  "valid": "false if any BLOCK-on-unknown item is UNKNOWN"
}
```

Rules that apply to every row:

- **Deterministic lookup first.** Inference is permitted only where a row
  explicitly names it; an inferred value is marked `resolved_by:
  inference:*` and is never silently upgraded to lookup-grade.
- **No corpus dumps.** Resolution is an indexed query or a bounded read,
  never a whole-repo / whole-manual ingest (§4).
- **Invalidation is by revision, not by age.** A cached item is STALE when
  its `source_revision` no longer matches the source, per §4 ("invalidate
  cached context when its underlying revisions, dependencies, contracts
  or policies change"). A TTL alone never invalidates and never validates.
- **UNKNOWN is a value, not an error to paper over.** Each row states
  whether UNKNOWN blocks mutation or permits flagged progress.

## The 20 items

### 1. task — the operator's actual requested outcome, scope, acceptance criteria, prohibitions (§4.1–2)
- **Source of truth:** the task assignment itself (operator directive /
  lane brief), preserved verbatim; standing prohibitions from SOUL.md §8
  and the directive §12.
- **Resolution:** lookup — copy from the assignment record; never
  paraphrase into the envelope. Acceptance criteria must be executable
  predicates or marked UNKNOWN.
- **Invalidates on:** operator correction or superseding directive.
- **On UNKNOWN:** **BLOCK.** Mutating without a resolved outcome and
  prohibitions is the exact failure the envelope exists to prevent.

### 2. repo — repository identity and canonical implementation (§4.3)
- **Source of truth:** the repo's own `.git` (root path, remote set) plus
  the estate rule "one canonical implementation per capability" (SOUL.md
  §1/§5) and the capability registry's `paths`/`owner` fields.
- **Resolution:** lookup — `git rev-parse --show-toplevel`, `git remote`;
  canonical-vs-copy determination from the registry record for the
  capability being touched.
- **Invalidates on:** repo moved/renamed, registry record superseded.
- **On UNKNOWN:** **BLOCK** for mutation (editing a non-canonical copy is
  silent-loss risk); PROCEED for read-only analysis, flagged.

### 3. worktree — worktree identity, branch, revision, dirty state; concurrent work & ownership (§4.4–5) — **GROUNDED**
- **Source of truth:** live git state, cross-checked against
  `~/workspace/praxis-janitor/janitor-inventory.jsonl`, whose per-repo
  records carry `is_git` and `dirty_state` (porcelain line count, or
  `"UNKNOWN"`). Grounded: inventory v1 read directly by this lane —
  27,425 records, 170 repos, 64 dirty.
- **Resolution:** lookup — `git --no-optional-locks status --porcelain`,
  `git rev-parse HEAD`, `git worktree list`. The inventory is a snapshot;
  live git wins on disagreement, and the disagreement itself is recorded.
- **Invalidates on:** HEAD moves, dirty count changes, another agent's
  receipt touches the same tree.
- **On UNKNOWN:** **BLOCK** mutation. Dirty state unknown = preservation
  state unknown (§12); the polymath-factory case in this lane (status
  took >90 s) shows UNKNOWN must be a real, reachable value, not a
  theoretical one.

### 4. language+version — language, edition, compiler, toolchain (§4.6)
- **Source of truth:** repo manifests — `Cargo.toml` (`edition`,
  `rust-version`), `rust-toolchain.toml` where present, lockfiles.
- **Resolution:** lookup — parse the manifest; confirm with
  `rustc --version` / the active toolchain. Manifest wins over ambient
  toolchain.
- **Invalidates on:** manifest or toolchain file changes.
- **On UNKNOWN:** **BLOCK** code generation/compilation; PROCEED for
  reading. Compiling against a guessed edition produces plausible,
  wrong-shaped code.

### 5. paradigm — programming paradigm in force (§5 chain)
- **Source of truth:** SCHEMA-ONLY (no estate index of paradigms exists).
  Nearest evidence: the repo's own architecture docs and the shape of the
  existing code.
- **Resolution:** **inference permitted** — inferred from code structure
  and docs, marked as inference, low authority. Never overrides a
  contract or a manual.
- **Invalidates on:** architecture doc revision, major refactor landing.
- **On UNKNOWN:** PROCEED, flagged. Paradigm guides style, not
  correctness; blocking on it would stall work for a soft signal. Any
  conflict between inferred paradigm and a binding manual resolves to
  the manual (§5: never silently resolve a material contradiction —
  escalate via item 19 instead of guessing).

### 6. architecture — architectural layer and composition (§4.8, §5 chain)
- **Source of truth:** SCHEMA-ONLY as an index; partially resolvable from
  capability registry records (`owner`, `paths`, composition notes) and
  STITCH/TETRIS composition manifests where they exist.
- **Resolution:** lookup where a registry/manifest record names the
  layer; inference otherwise, marked.
- **Invalidates on:** composition manifest change, registry supersession.
- **On UNKNOWN:** PROCEED for work inside one existing component;
  **BLOCK** for creating a new component or layer — placing new code at
  a guessed layer manufactures the duplication §11 forbids.

### 7. capability+version — capability being created/changed/integrated, and existing implementations (§4.9–10) — **GROUNDED**
- **Source of truth:** `~/workspace/capability-registry/registry.jsonl`
  (281 records). Grounded: read directly by this lane — records carry
  `id` (sha256), `hash` (record hash chain), `name`, `owner`, `paths`,
  `symbols`, `io_in`/`io_out`, `ladder` grade, `last_verified`.
- **Resolution:** lookup — query by capability name/symbol via the
  registry or `capability_index_retrieval` (registry id 42547f18bd51,
  INTEGRATION-VERIFIED). "Existing implementations" is this same lookup:
  a capability with a registry record and a non-DISCOVERED grade is
  presumed to exist until disproven in source.
- **Invalidates on:** registry record hash changes, `last_verified`
  superseded, source at `paths` changes hash.
- **On UNKNOWN:** **BLOCK** building a new implementation (the Ordinary
  Rust Test / recovery law: exhaust the registry before inventing);
  PROCEED for modifying a located implementation.

### 8. interface contract — callers, consumers, upstream/downstream interfaces (§4.11–12) — **GROUNDED (partial)**
- **Source of truth:** the registry record's `callers`, `io_in`,
  `io_out`, `symbols` fields (grounded: present in records read by this
  lane), verified against source via IX (`ixrs`) — source remains
  authoritative where they disagree.
- **Resolution:** lookup — registry first, IX `impact`/`neighbors` for
  the live consumer set, source read for the final word.
- **Invalidates on:** any change to the interface's symbols or to a
  consumer in the impact set.
- **On UNKNOWN:** **BLOCK** changing a public interface (unbounded blast
  radius); PROCEED for internal, non-interface changes. Partial
  grounding note: 8 of the registry's records historically carried
  UNKNOWN I/O with named reasons — UNKNOWN here is expected and must
  stay visible, not be filled by inference.

### 9. dependencies — frameworks, libraries, pinned dependencies (§4.7)
- **Source of truth:** SCHEMA-ONLY as a resolved envelope item; raw
  material is `Cargo.lock` / manifests in the repo.
- **Resolution:** lookup — parse the lockfile (exact versions), never
  resolve "latest". Transitive set comes from the lockfile, not from
  re-resolution.
- **Invalidates on:** lockfile hash change.
- **On UNKNOWN:** **BLOCK** adding or upgrading a dependency; PROCEED
  for work within the pinned set. An unpinned dependency set makes the
  build non-reproducible (§11).

### 10. domain — domain ontology and conventions (§4.15, §5 chain)
- **Source of truth:** SCHEMA-ONLY. Estate ontology systems GO-50 /
  CO-25 / D-25 / IO-25 exist as doctrine (SOUL.md §1) but no per-task
  domain-resolution index exists yet — that is PRAXIS graph work (§3),
  not built.
- **Resolution:** lookup against binding manuals where they exist for
  the domain; inference otherwise, marked, and subordinate to manuals.
- **Invalidates on:** manual revision, ontology record supersession.
- **On UNKNOWN:** PROCEED, flagged — except where the domain carries
  regulated/preservation semantics (legal, medical, evidence), where
  UNKNOWN domain rules **BLOCK** mutation.

### 11. environment — runtime environment, filesystem, OS constraints (§5 chain)
- **Source of truth:** SCHEMA-ONLY as an envelope item; measurable facts
  live in RESOURCE-BASELINE.md (btrfs semantics, swap pressure) and the
  host itself (`uname`, filesystem of the target path).
- **Resolution:** lookup/command — measure the actual target environment;
  never assume the dev environment is the deployment environment.
- **Invalidates on:** host/VM replacement (a known event class on this
  estate), filesystem or mount change.
- **On UNKNOWN:** **BLOCK** for environment-sensitive operations
  (filesystem mutation semantics, syscall/confinement work — cf. Sun
  Eater P6, where Landlock behaviour is environment-specific); PROCEED
  for pure computation.

### 12. applicable standards — binding standards, manuals, style/engineering rules (§4.13–15)
- **Source of truth:** SCHEMA-ONLY as a resolution mechanism; the
  standards themselves are real and read by this lane: SOUL.md
  (constitution, retrieval law, computational competence), AGENTS.md
  lessons, and the PRAXIS-JANITOR directive itself. PRAXIS (§3) is the
  future index that makes this a lookup; today it is a bounded manual
  read of named documents, not a corpus dump.
- **Resolution:** lookup over a *named document list* attached to the
  task class; inference never creates a standard.
- **Invalidates on:** any named document's revision change.
- **On UNKNOWN:** PROCEED with the estate defaults (SOUL.md) and flag —
  absence of a task-specific standard never suspends the standing
  constitution.

### 13. known failure modes — applicable Pain Graph failure classes (§4.16) — **GROUNDED**
- **Source of truth:** `~/workspace/sun-eater/pain-taxonomy.jsonl` —
  grounded: read directly by this lane. 13 rows (AM-01…AM-12 named
  mechanism classes + AM-99 residual UNKNOWN), each carrying `failure`,
  `causal_mechanism`, `prevention_capability`, `acceptance_test`,
  `count_unmapped`, and `verification_receipt` — **null on all rows
  today**: the §7 prevention chain is specified, its receipts UNBUILT.
  The full corpus register is `~/workspace/pain-graph/ranked.jsonl`
  (18,264 records).
- **Resolution:** lookup — match the task's capability/API surface
  against taxonomy `locus_top`/`frameworks_top`/symptom fields; AM-99
  (3,737 records) is the explicit "no named class fits" value.
- **Invalidates on:** taxonomy revision, new Pain Graph records
  classified into a class the task touches.
- **On UNKNOWN:** PROCEED, flagged — and the flag is load-bearing: an
  UNKNOWN here means "no demonstrated prevention", so the task's own
  verification (item 14) must carry the weight. Per §7 a failure class
  is closed only by demonstrated enforcement on the execution path;
  an envelope that hides UNKNOWN failure modes would fake that closure.

### 14. verification requirements — existing tests, fixtures, acceptance batteries; what proof this task needs (§4.18, §15)
- **Source of truth:** SCHEMA-ONLY as an envelope item; material lives
  in the repo's test tree, the registry record's `tests` field
  (grounded: present in registry records), the taxonomy's
  `acceptance_test` field for touched failure classes, and the SOUL.md
  §6 verification ladder.
- **Resolution:** lookup — enumerate tests from the registry record +
  repo test tree; the required ladder grade comes from the task's risk
  class (§15), never from a hardcoded test count (§15: fixed counts are
  not a quality definition).
- **Invalidates on:** test tree change, registry record change,
  acceptance battery revision.
- **On UNKNOWN:** **BLOCK** promotion/claiming completion; PROCEED for
  doing the work. You may work without a known battery; you may not
  claim a grade without one.

### 15. resource constraints — predicted consumption and admission (§4.19, §9) — **GROUNDED**
- **Source of truth:** `~/workspace/praxis-janitor/RESOURCE-BASELINE.md`
  (measured baseline: btrfs, 268,417,609,728 B total; swap in active use)
  and `~/workspace/praxis-janitor/resource-series.jsonl` (the §9 time
  series, started by this lane — 3 points, see baseline addendum).
  Grounded: both files read/written by this lane.
- **Resolution:** lookup + measurement — current headroom from the
  latest series sample; predicted demand from the workload's own prior
  measured runs where they exist. **No fixed free-space thresholds**
  (§9 forbids them); admission is estimate-vs-measured-headroom with
  reservation.
- **Invalidates on:** every new series sample (headroom is a moving
  value); workload class change.
- **On UNKNOWN:** predicted demand UNKNOWN → **BLOCK** unrestricted
  execution; admit only a bounded measurement run first (§9 verbatim:
  "If a workload's resource requirements are unknown, measure them
  under bounded conditions before admitting unrestricted execution").
  Current-headroom UNKNOWN (stale series) → BLOCK admission until a
  fresh sample exists; the sampler is one command and seconds cheap,
  so staleness is never an excuse.

### 16. authority limits — what this task/agent may and may not do (§4.2, SOUL §8)
- **Source of truth:** SCHEMA-ONLY as a per-task record; standing
  content is SOUL.md §8 (internal reversible engineering authorized;
  spending, public communications, secret rotation, irreversible
  external actions require explicit per-task authorization; no
  destructive git operations) and directive §12 (no autonomous
  deletion classes).
- **Resolution:** lookup — standing rules + the task assignment's
  explicit grants; the *narrower* of the two wins.
- **Invalidates on:** operator instruction, assignment change.
- **On UNKNOWN:** **BLOCK** the specific action whose authority is
  unknown; PROCEED with everything clearly inside standing authority.
  Authority is never inferred from capability or from a similar past
  task.

### 17. preservation requirements — what must survive this task, and rollback (§4.20, §10–§13) — **GROUNDED (partial)**
- **Source of truth:** directive §§10–13 plus
  `janitor-inventory.jsonl`'s per-unit `preservation` field (REQUIRED /
  REPRODUCIBLE) — grounded: inventory read by this lane (27,412 REQUIRED
  / 13 REPRODUCIBLE). Per-repo dirty-worktree classes are in
  `dirty-worktrees.md` (companion deliverable).
- **Resolution:** lookup — preservation class of every path the task
  touches, from the inventory, refreshed by live git state (item 3).
  Unknown provenance ⇒ preservation REQUIRED (§8/§12) — the default is
  preserve, never delete.
- **Invalidates on:** inventory refresh, dirty-state change.
- **On UNKNOWN:** **BLOCK** any destructive or overwriting step against
  the unclassified path; PROCEED for additive/read-only work. This is
  the §12 rule operationalized: disk pressure is never deletion
  authority, and neither is an unresolved envelope row.

### 18. external-resource policy — which external resources may be used, for what (§2) — **GROUNDED**
- **Source of truth:** `~/workspace/praxis-janitor/EXTERNAL-RESOURCES.md`
  — grounded: the §2 verification report. Of ~20 candidates, only Groq,
  Cerebras, and NVIDIA NIM passed an actual authenticated invocation on
  2026-12-01; the Exchange/ai-router pool is configured-but-unreachable
  from this sandbox (egress proxy 403); quota is measured for ZERO
  resources (all figures asserted). Doctrine defaults from SOUL.md §7
  provider routing (generation DeepSeek first — now flagged as resting
  on assertion; volume Groq; embeddings NVIDIA NIM; critique Gemini via
  ai-router).
- **Resolution:** lookup — a resource is usable for a workload class
  only at ladder status VERIFIED for that class, with the
  confidentiality screen from EXTERNAL-RESOURCES.md (secrets, operator
  data, ledger/memory, unpublished source never leave).
- **Invalidates on:** any failed invocation, quota/ladder re-test, or
  policy change. A resource's status decays: VERIFIED is a dated claim,
  re-earned by invocation, per §2 ("never confuse configured with
  functioning").
- **On UNKNOWN:** **BLOCK** sending anything to the resource; PROCEED
  with local execution. An unverified resource is treated as
  non-existent for planning and as untrusted for data.

### 19. escalation conditions — when the task must stop and surface (§5, §15)
- **Source of truth:** SCHEMA-ONLY. Standing triggers: material
  contradiction between resolved items (§5 — never silently resolve by
  guessing), authority boundary (item 16), preservation conflict
  (item 17), resource admission failure (item 15), verification
  impossibility (item 14).
- **Resolution:** lookup — the trigger list is fixed data; detecting a
  trigger is a deterministic comparison over the other 19 items.
- **Invalidates on:** directive/SOUL revision.
- **On UNKNOWN:** PROCEED — escalation conditions being partially
  unknown does not itself escalate (that would deadlock every task);
  but a *detected* trigger with unknown severity escalates. Named gap:
  until PRAXIS encodes these as data, detection depends on the
  executing agent actually comparing the items — recorded as a schema
  limitation, not hidden.

### 20. unknowns — the envelope's own explicit unknown set
- **Source of truth:** the envelope itself. Every other item's UNKNOWN /
  STALE status is collected here verbatim, with the reason resolution
  failed (source absent, source contradictory, timeout, not yet
  indexed).
- **Resolution:** mechanical aggregation — no inference. This row is
  what makes the envelope honest: a consumer can see the whole
  uncertainty surface in one place instead of discovering it mid-task.
- **Invalidates on:** any item's status change (the set is derived, so
  it is recomputed, never edited directly).
- **On UNKNOWN:** n/a — this row *is* the unknowns. The envelope is
  `valid:false` iff any BLOCK-on-unknown item appears here; a task may
  still proceed on a `valid:false` envelope only for the PROCEED-flagged
  subset of its work, and the final receipt must carry this row so the
  claim's evidence boundary is visible (§6: never promote beyond
  demonstrated evidence).

## Grounding summary

Grounded in estate sources actually opened by this lane (6 items):
3 (janitor inventory), 7 (capability registry), 8 (registry I/O fields,
partial), 13 (pain taxonomy), 15 (resource baseline + series),
17 (inventory preservation field, partial), 18 (external-resources
report + SOUL routing) — that is 7 rows with at least partial grounding.
All other rows are **schema-only**: the shape is defined, the resolver
does not exist yet, and no claim is made that resolution works today.
Building the resolvers is §19 step 4 work; this document is its spec.

## Known limitations of this schema

- No resolver implementation exists; nothing consumes this envelope yet.
- Items 5, 6, 10, 12, 19 depend on PRAXIS (§3) indexes that are not
  built; their "source of truth" names documents, not queryable stores.
- The registry grounding for items 7–8 inherits the registry's own
  known staleness (e.g. entry ae17564af8d8 still says PL signed
  checkpoints do not exist after Sun Eater P4 built them — recorded in
  RESOURCE-BASELINE.md); envelope resolution must surface source
  revision so consumers can judge freshness.
- Contradiction handling between items is specified (§5: escalate,
  never guess) but not mechanized.
