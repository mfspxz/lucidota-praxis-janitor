# CONTEXT RESOLVER + PRAXIS GRAPH v1 — lane report (2026-12-01)

Directive: OPERATION PRAXIS × JANITOR §3 (PRAXIS graph), §4/§5
(Engineering Context Envelope), §19 step 4. Inputs: CONTEXT-ENVELOPE.md
(schema v1), the founding JANITOR artifacts, the capability registry
(295 records, consolidation 4), the pain taxonomy (13 rows), the P1
compiled clause set, RUST-69.md, PATTERN-BACKOFFICE.md.

Everything below was built with python3 stdlib + native commands only.
No cargo builds (registry sources are deleted; compilation is
impossible on this box right now), no LLM calls anywhere in the
machinery, no git commits, no deletions, no Drive. All new artifacts
live under `~/workspace/praxis-janitor/`.

## 1. What was built

| Artifact | What it is |
|---|---|
| `context_resolver.py` | Deterministic Context Envelope resolver v1 (see §2) |
| `examples/task-worklease-cancel-seam.md`, `examples/task-manual-policy.md` | Assignment records for the two demonstrations (item 1 copies them verbatim) |
| `examples/envelope-a-worklease-cancel-seam.json` | Worked envelope A (§3) |
| `examples/envelope-b-manual-policy.json` | Worked envelope B (§3) |
| `build_praxis_graph.py` | Deterministic PRAXIS graph builder (rerunnable; same inputs → same ids) |
| `praxis-graph.sqlite` | Canonical graph store (schema in §4) |
| `praxis-graph-nodes.jsonl` / `praxis-graph-edges.jsonl` | JSONL exports of the same graph |
| `praxis-graph-build.json` | Build manifest: sha256 of every source artifact + all counts |

## 2. The resolver

`context_resolver.py --task-file BRIEF --repo PATH [--crate REL]
[--capability NAME | --capability-id HEX] [--pain-class AM-xx]
[--out ENVELOPE.json]`

Emits the CONTEXT-ENVELOPE schema record shape: per item — `value`,
`status`, `source`, `source_revision`, `resolved_by`, `invalidates_on`,
`on_unknown`. Statuses: `RESOLVED` / `UNKNOWN-BLOCK` /
`UNKNOWN-PROCEED` (per the schema's per-item rule) and `UNRESOLVED`
(no working mechanism — the missing mechanism is named in the item's
note). Invalidation is by revision (file sha256, git HEAD, host
boot_id), never TTL. Envelope ids are sha256 of canonical JSON.

### Coverage: 18 of 20 items have working resolvers

| # | Item | Mechanism (authoritative source actually opened) |
|---|---|---|
| 1 | task | Verbatim copy + sha256 of the assignment file |
| 2 | repo | `git rev-parse --show-toplevel`, `git remote -v`; registry owner/paths cross-check |
| 3 | worktree | Live `git status --porcelain` (crate-scoped when `--crate` given), HEAD, branch, `git worktree list`; JANITOR inventory cross-check with disagreement recorded, live git wins |
| 4 | language+version | Manifest parse (edition, rust-version), toolchain-file probe, `rustc --version` |
| 5 | paradigm | **UNRESOLVED** — see below |
| 6 | architecture | Registry record owner/paths + crate manifest description |
| 7 | capability+version | Indexed lookup over registry.jsonl (exact name preferred over substring); record hash as revision |
| 8 | interface contract | Registry record callers/io_in/io_out/symbols of the matched capability |
| 9 | dependencies | Cargo.lock pinned versions × crate manifest requirements (workspace deps resolved via root manifest); lockfile sha256 as revision |
| 10 | domain | **UNRESOLVED** — see below |
| 11 | environment | Live measurement: uname, df -B1, stat -f, /proc/meminfo, boot_id |
| 12 | standards | Named document list (live SOUL.md, ~/AGENTS.md, the directive, RUST-69.md for Rust targets) with per-doc sha256 |
| 13 | known failure modes | Pain taxonomy lookup: explicit class, prevention-capability match, or taxonomy text naming the crate; AM-99 residual always carried |
| 14 | verification | Registry record `tests` field + crate `tests/` tree listing |
| 15 | resource constraints | **Resolver works; value partially unknown by design** — headroom measured live + latest resource-series sample; predicted demand is UNKNOWN (no per-workload measured-run index exists), so the item reports UNKNOWN-BLOCK per §9: unknown demand admits only a bounded measurement run |
| 16 | authority limits | Bounded section extraction of SOUL.md §2.4 reserved actions from the live file (fixed once against the Rev 2.0 plain-line format; bullet fallback retained) |
| 17 | preservation | JANITOR inventory record for the repo/crate path; §12 default (unknown ⇒ REQUIRED) stated |
| 18 | external resources | EXTERNAL-RESOURCES.md per-resource table parsed; only VERIFIED-by-invocation resources listed as usable |
| 19 | escalation conditions | Mechanical comparison over items 1–18 (deterministic trigger detection) |
| 20 | unknowns | Mechanical aggregation of every non-RESOLVED item with its reason |

### The two UNRESOLVED items, honestly

- **5 paradigm** — the schema *permits inference* for this item. This
  resolver is deterministic-only by design (Computers First: no LLM in
  the resolution path), and no estate paradigm index exists. The item
  stays UNRESOLVED with that mechanism gap named rather than guessed.
  On-unknown policy is PROCEED, so this does not block work.
- **10 domain** — ontology doctrine (GO-50 / CO-25 / D-25 / IO-25)
  exists as prose in SOUL.md §1; there is no queryable per-task
  domain source. PRAXIS graph v1 indexes knowledge but does not yet
  resolve a task's domain. PROCEED per schema, with the schema's
  regulated-domain BLOCK caveat carried in the note.

Both demonstration envelopes therefore report `valid: false` — driven
by item 15 (UNKNOWN-BLOCK), which is the schema working as designed:
neither demo task may run *unrestricted* until its demand is measured.

## 3. Worked examples

### A — guardwire-graph worklease/cancel seam (Capabilities substrate)

Target: organelles repo, crate `crates/guardwire-graph`, capability
"Durable work leases" → registry record `e79731386c68…`
(INTEGRATION-VERIFIED, last_verified 2026-12-01). 18/20 RESOLVED.
Notable resolved facts, all read live:

- Worktree: branch `pipe-wave/ci-repair`, HEAD `641e58dd…`, 4
  worktrees; scoped dirty state is a single porcelain entry —
  `?? crates/guardwire-graph/` — i.e. **the entire crate is untracked
  in git**, a preservation-relevant fact the envelope surfaces
  mechanically. The JANITOR inventory snapshot (dirty_state 49,
  repo-wide, earlier) disagrees in scope; the disagreement is recorded
  in the envelope and escalated as a trigger, per schema item 3/19.
- Dependencies: 12 direct deps with lockfile pins (ref-guards 1.0.0,
  ref-lease-queue 1.0.0, host-boundary 1.0.0, landlock 0.4.7,
  seccompiler 0.5.0, pl 0.1.0, graphapp 0.1.0, …).
- Known failure modes: AM-08 (auth-or-provider-config) matched because
  its taxonomy acceptance test physically lives in
  `guardwire-graph/src/toolerr.rs`; AM-99 residual (3,737) carried.
- Verification: registry `tests` field carries the P10 lane dogfood
  and the independent P10 audit descriptions; the crate has no
  `tests/` directory (test_files empty — true, not a resolver miss).
- Unknowns: paradigm, domain (UNRESOLVED), resource_constraints
  (UNKNOWN-BLOCK). Escalation triggers detected: the BLOCK item and
  the worktree snapshot disagreement.

### B — Manuals substrate: manualforge + executable manual policy

Target: manualforge repo, capability "Executable manual policy" →
registry record `6da1085a9e81…` (INTEGRATION-VERIFIED), pain class
AM-04 given explicitly. 18/20 RESOLVED. Notable facts:

- Worktree: branch `master`, HEAD `93553756…`, 7 dirty entries
  (SPEC.md + src/main.rs modified; clauses-eval/, kernel-proof/,
  manuals/, tests/ untracked) — matches the P1 receipt's account.
- Language: edition **2024** (estate's newest), rustc 1.99.0.
- Dependencies: **zero** — manualforge's `[dependencies]` is empty;
  the Manual Forge compiler is a pure-std tool. The resolver reports
  the empty pinned set as RESOLVED, correctly.
- Failure modes: AM-04 (schema-serialization-validation, 934
  unmapped, INTEGRATION-VERIFIED prevention) + AM-99 residual.

## 4. PRAXIS graph v1

Format: SQLite (`praxis-graph.sqlite`) + JSONL exports. Schema:

```sql
nodes(id TEXT PRIMARY KEY,  -- sha256 of canonical JSON {type, key}
      type TEXT, substrate TEXT, name TEXT,
      props TEXT /*json*/, source_path TEXT, source_revision TEXT)
edges(id TEXT PRIMARY KEY,  -- sha256 of canonical JSON {src,dst,type}
      src TEXT, dst TEXT, type TEXT,
      evidence_source TEXT, evidence_detail TEXT)
-- indexes on nodes(type), nodes(substrate), edges(src/dst/type)
```

Every edge carries the artifact that evidences it (`evidence_source`
+ `evidence_detail`). **No inferred edges exist in v1** — the edge
vocabulary has no "inferred" type because nothing was inferred; where
a match could not be made unambiguously, no edge was emitted and the
build manifest says so (see deficiencies).

### Counts: 585 nodes, 761 edges

Nodes by substrate (incl. the substrate node itself):

| Substrate | Nodes | Composition |
|---|---:|---|
| Capabilities | 296 | 295 registry records + substrate |
| Empirical Memory | 132 | 70 receipts-index entries, 32 assurance grades, 27 integration receipt/report files, ledger store, resource series + substrate |
| Praxis | 73 | 69 RUST-69 rule points (complete 1–69, verified), SOUL.md + RUST-69.md standard docs, Backoffice pattern + substrate |
| Context | 46 | 20 envelope items, 3 context docs (directive, envelope schema, external-resources), 19 external resources, inventory summary, 2 worked envelopes + substrate |
| Manuals | 24 | composed-organism manual, 11 §9 clauses, 11 compiled constraints K001–K011 + substrate |
| Pain | 14 | 13 taxonomy classes + substrate |

Semantic edges (182; the remaining 579 are `part_of` membership):

| Edge | n | Evidence |
|---|---:|---|
| contained_in (rule → RUST-69) | 69 | numbered points in RUST-69.md |
| defined_in (envelope item → schema doc) | 20 | CONTEXT-ENVELOPE.md item sections |
| documented_in (resource → report) | 19 | EXTERNAL-RESOURCES.md table |
| verified_by (pain class → receipt) | 12 | taxonomy `verification_receipt` fields |
| compiles_to (manual clause → constraint) | 11 | constraints.json log entries carry each clause's section/line/span |
| clause_of (clause → manual) | 11 | same |
| enforced_by (constraint → Executable manual policy capability) | 11 | registry record paths + P1B wiring receipt |
| supports (receipts-index entry → capability) | 9 | receipts-index id == registry id (only 9 of 70 match — see deficiencies) |
| prevented_by (pain class → capability) | 7 | taxonomy `prevention_capability.existing` (AM-01/04/05 → Manifest law; AM-07, AM-08, AM-09, AM-10 → their records) |
| depends_on (dispatcher → capability) | 6 | guardwire-graph Cargo.toml path deps, matched by resolved-path tail against records' first paths (ref-guards→Decision kernel, ref-lease-queue→Lease queue, host-boundary, proof-ledger→PL-1 CLI, fabric-dispatch→DurableEffectLog + Orphan recovery) |
| resolves (envelope → capability) | 2 | the two worked envelopes' item-7 matches |
| shares_primitive_with (Backoffice pattern → Lease queue) | 1 | PATTERN-BACKOFFICE.md text |
| composes (worklease → Lease queue) | 1 | worklease registry record paths ("consumed unmodified") |
| compiled_by (manual → P1 receipt) | 1 | no registry record exists for the `mf` compiler — edge points at the P1 receipt and the detail names the gap |
| incorporated_into (RUST-69 → SOUL.md) | 1 | SOUL.md §15 |
| derived_from (envelope schema → directive) | 1 | CONTEXT-ENVELOPE.md header |

Demonstrated queries (run against the sqlite store): pain class →
prevention capability (the 7 rows above); manual clause → constraint
(all 11 §9 clauses map to K001–K011 with spans); substrate coverage
via `part_of`; JUDGMENT-vs-enforcement split of the 69 points (17 of
69 carry an explicit JUDGMENT marker in their parsed enforcement
field; 0 rules lack an enforcement marker entirely).

## 5. Remaining deficiencies

1. **Items 5 and 10 have no resolver** (paradigm, domain) — named
   above. Closing them needs either a PRAXIS applicability index
   (directive §3 work) or a sanctioned inference step, which this
   resolver deliberately does not perform.
2. **Item 15's predicted demand is structurally UNKNOWN.** No
   per-workload measured-run index exists; until JANITOR accumulates
   one (resource series + run receipts), every envelope will carry
   this UNKNOWN-BLOCK. That is §9 working as intended, but it means
   `valid: true` envelopes are currently unreachable.
3. **Item 8 is registry-only.** IX (`ixrs`) cross-check of the live
   consumer set was not run (source remains authoritative where
   registry and source disagree); the envelope note says so.
4. **Receipts-index linkage is thin:** only 9 of 70 receipts-index
   entries carry ids that match registry record ids, so 61 empirical
   entries sit in the graph with no `supports` edge. The index's id
   discipline, not the graph, is the gap.
5. **Two dispatcher path deps have no unambiguous registry match**
   (fabric-types; kernel-bench/graphapp — three graphapp records
   share the path segment and none names the kernel-bench instance),
   so no `depends_on` edge was emitted for them. Recorded in
   `praxis-graph-build.json` under `dependency_match_notes`.
6. **The Manual Forge compiler (`mf`) has no capability registry
   record** — the manual's `compiled_by` edge therefore targets the
   P1 receipt instead of a capability. A registry gap, surfaced by
   the graph, not a graph gap.
7. **Registry staleness is inherited, visibly:** envelope source
   revisions are record hashes + file sha256s, so a consumer can
   judge freshness; consolidation 4 already fixed the known
   ae17564af8d8 contradiction, but the graph is only as current as
   the registry it was built from (build manifest pins its sha256:
   `af41eaab…`).
8. **External-resource statuses are dated claims** (2026-12-01
   report). The resolver and graph carry the report date; neither
   re-invokes resources, per the lane's constraints.
9. **Nothing consumes the envelope yet.** The resolver is a CLI, not
   yet wired into lane dispatch (directive §19 step 5). The graph is
   queryable via sqlite3/JSONL but has no serving layer.
10. **Taxonomy substrate is summary-level by design** (13 classes);
    the 18,264-record Pain corpus (ranked.jsonl) is represented only
    through the taxonomy rows' counts, not per-record nodes.
