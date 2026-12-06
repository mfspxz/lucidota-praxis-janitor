# preservation-gate

The deterministic preservation gate designed in
`~/workspace/praxis-janitor/PRESERVATION-INVARIANT.md` (incident
reconstruction: `~/workspace/abolish-bureaucracy/hygiene/INCIDENT-RECONSTRUCTION.md`).

A caller presents a **DestructionRequest**; the gate returns exactly one
of **PERMIT** (a single-use, digest-bound permit token) or **REFUSE**
(with the failed preconditions named). Standing law implemented: *no
destructive operation without (1) exact pre-op inventory, (2) a verified
recoverable copy of every unique object, (3) independent destination
verification, (4) explicit scoped operator authority, (5) a
machine-enforced postcondition, (6) a Proof Ledger receipt. A receipt
must not establish its own correctness; missing preservation evidence =
deterministic REFUSAL.*

Zero dependencies — pure `std` Rust (SHA-256/SHA-512 and Ed25519 are
implemented in-crate and cross-validated: SHA-512 against the system
`sha512sum`/hashlib, Ed25519 against an OpenSSL-generated fixture and
against the estate's own wsig manifest signatures). Builds and tests
fully offline with an empty cargo registry:

```
~/.cargo/bin/cargo test --offline
```

## Layout

- `src/model.rs` — DestructionRequest / Permit / Authority / Scope /
  PreservationProof / RebuildReceipt, canonical-JSON serialization,
  request digest.
- `src/gate.rs` — the gate: six precondition evaluators, permit store,
  TOCTOU re-check at execution, postcondition catalogue
  (`TreeDelta`, `FreeSpaceBound`, `SiblingDigestStable`), freeze flag.
- `src/inventory.rs` — filesystem inventory + streaming hashes, copy
  index, destination identity (sha256 of canonical path).
- `src/ledger.rs` — Proof Ledger interface: read-only liveness probe;
  guarded receipt append (lock file, torn-tail refusal, read-back
  verification).
- `src/ed25519.rs` — Ed25519 sign/verify (cofactored verification,
  strict `S < l`), wsig1 envelope (`wsig1:<key_id>:<sig_hex>`,
  `key_id` = first 16 hex of SHA-256(pubkey)), compatible with the
  estate's `wsign.rs`.
- `src/sha2.rs`, `src/json.rs`, `src/timeutil.rs` — hashing, canonical
  JSON, ISO-8601 ⇄ unix.
- `src/bin/pgate.rs` — the CLI (Fossil Backoffice pattern: a short-lived
  process per operation, **no daemon**).

## The six checks, and the evidence each one trusts

| # | Check | Evidence (never the requester's word) |
|---|-------|----------------------------------------|
| 1 | Exact pre-operation inventory | The gate walks and hashes the targets itself; the caller's target list is a *claim* and must equal the gate-derived set (path, digest, bytes) exactly — a directory claim binds to its subtree inventory digest |
| 2 | Verified recoverable copy of every unique object | Gate read-back: the gate hashes the destination itself (copy index); or duplication — the same digest read at an independent location outside the blast radius; or regenerability — **only** a wsig1-signed rebuild receipt plus a build-output path class (`…/target/…`). An unprobed regenerability claim refuses by name |
| 3 | Independent destination verification | Destination identity resolved by the gate (sha256 of canonical path), outside the blast radius in both directions; `staging` destinations additionally require a restore-exercise record on the ledger naming that destination (an upload response is not proof of recoverability) |
| 4 | Explicit scoped operator authority | wsig1 (Ed25519) signature verified against the estate key registry: a scoped grant binds (operation, target-set digest, expiry, use_count = 1); a signed class policy binds (operation, path-class prefix, regenerability requirement, expiry). **Prose is refused by name** — a brief, a memory file, or a quoted chat order is not machine authority |
| 5 | Machine-enforced postcondition | The operation class must be covered by the predicate catalogue (local removals only in this implementation; e.g. `GitResetHard`, `DriveDelete`, `DbDrop` are not permitted at all). `FreeSpaceBound` requires a min ≤ max byte window |
| 6 | Proof Ledger receipt + liveness | Read-only liveness probe of `~/ledger` (tail record parses, last-append within the policy bound, no future skew) — **a silent ledger refuses everything**. A permit issues only after the gate's own receipt append is read-back-verified in the ledger; receipts point at recomputable digests and third-party records, never at themselves |

Execution re-derives the target set (TOCTOU): any change since issuance
invalidates the permit and writes an incident record. The permit is
consumed *before* anything is unlinked. A postcondition failure sets
the gate's `FROZEN` flag — while it exists, every evaluation and
execution refuses (check 0) until an operator clears it after incident
review.

## CLI

Global flags precede the subcommand: `--state-dir`, `--ledger-dir`,
`--pubkey <hex>` / `--pubkey-file <path>` (repeatable; default: the
estate's `~/workspace/proof-ledger/WSIG_PUBKEY`), `--copy-root <path>`,
`--now <unix>`, `--ledger-max-age <s>`, `--permit-ttl <s>`.

```
pgate request --file req.json          # PERMIT (exit 0) / REFUSE (exit 1)
pgate verify  --permit <id>            # read-only: consumed/expired/digest
pgate execute --permit <id> --requester <p> --lease <l>
pgate probe-ledger                     # liveness probe, read-only
pgate inventory <path>...              # gate inventory + digest (JSON)
pgate authority-scope --operation Unlink --target-set-digest <hex> --expiry <unix>
pgate keygen  --seed-file <path>       # dev keypair (refuses overwrite)
pgate sign    --seed-file <path> --file <path>   # wsig1-sign exact bytes
```

### Granting authority (the signing flow)

1. Compute the target-set digest: `pgate inventory` over the claimed
   targets gives the per-object digests; the set digest is the
   inventory digest at claim granularity (the gate's verdict JSON also
   attests it as `inventory_digest` on check 1).
2. `pgate authority-scope …` prints the canonical scope bytes.
3. The grantor signs those exact bytes with wsig (estate `wsign` or
   `pgate sign`) and the resulting `wsig1:…` string goes into the
   request's `authority` object. Class policies and rebuild receipts
   sign their own canonical bytes the same way.

## Tests

`cargo test --offline` — unit tests (hash/field/scalar known vectors,
OpenSSL Ed25519 fixture, ledger probe shapes) plus `tests/gate_e2e.rs`:

- **Legitimate path end-to-end**: fully-evidenced request over a
  scratch tree → single-use digest-bound PERMIT → execute removes
  exactly the targets (siblings and archive copies byte-intact,
  TreeDelta postcondition passes, receipts on the ledger) → replaying
  the permit refuses as consumed.
- **Regression E-1** (`regression_e1_unprobed_regenerability_refuses`):
  a registry-shaped target justified by an *unprobed* regenerability
  claim — the exact cargo-registry deletion shape — refuses on check 2,
  both with prose authority (checks 2 + 4) and with a fully valid
  signed grant (check 2 alone: authority cannot substitute for
  evidence).
- **Regression: silent ledger** (`regression_silent_ledger_refuses`):
  a fully-evidenced request under a ledger whose last append is 45.5 h
  old — the incident window's shape — refuses on check 6; a missing
  ledger refuses likewise.
- One refusal per check, each isolated: manifest lie (1), claimed copy
  holding different bytes (2), staging destination without a
  restore-exercise record (3), destination inside the blast radius (3),
  expired / mis-scoped / forged authority (4), uncovered operation
  class `GitResetHard` (5); class-policy permits for signed-receipt
  build outputs and refusal outside the path class; freeze flag (0);
  TOCTOU invalidation, permit expiry, and requester/lease binding at
  execution; a CLI smoke test (`request` → `execute` → replay exit 1);
  and estate wsig interop (below).

## Estate wsig interop

`estate_wsig_interop` loads the published `WSIG_PUBKEY`, walks
`~/workspace/proof-ledger/signatures/manifest.jsonl` (~17k entries,
~6k resolving to existing files), and verifies — with this crate's
Ed25519 — entries under the published key_id whose recorded artifact
sha256 still equals the artifact's current bytes. Bounds, disclosed in
the test: artifacts over 8 MiB are counted, not hashed (many signed
artifacts are 100+ MB archives), and signature verification is capped
at 16 samples with every attempted verification asserted. Entries
whose artifact changed after signing are stale by the estate's own
records and are counted, not failed: e.g. at delivery time
`rs/src/ledger.rs` had been edited after its 2026-11-29 signing
(manifest sha256 `e1d8619b…` vs current `7770a5c3…`).

## Known limits

- JSON numbers are integer-token based in gate-read fields; floats are
  rejected where an integer is required (deliberate fail-closed).
- `FreeSpaceBound` is inventory byte-accounting over the target set,
  not a statvfs device measurement.
- Remote destinations (Drive) are UNKNOWN to the local gate and
  therefore refuse; only local destinations are resolvable.
- The copy index is built per evaluation from the named destinations
  plus configured roots — correct, not yet incremental.

## Integration points — NAMED, NOT ACTIVATED

This lane deliberately wires nothing live. The gate becomes binding
only when destructive call sites route through it:

1. **PATH shims** for `rm` / trash-emptying / `rclone delete` style
   entry points, following the existing `~/workspace/bin/git`
   git-guard precedent — a shim builds a DestructionRequest, calls
   `pgate request`, and only proceeds on a PERMIT + `pgate execute`.
2. **JANITOR / disk-campaign call sites**: campaign scripts stop
   deleting directly; every clearing operation becomes a request
   against pre-signed class policies (regenerable build outputs) or a
   scoped grant.
3. **Drive connector delete/overwrite path**: remote operations need a
   remote-destination resolver before check 3 can corroborate them;
   until then they refuse — by design.
4. **CI grep gate**: fail any estate change that calls
   `remove_file` / `remove_dir_all` / unlink outside this crate and
   the shim layer.
5. **Kernel/eBPF layer** (design §5): not required by the invariant;
   the sandbox denies `bpf()` (EPERM), and the design does not depend
   on it.
