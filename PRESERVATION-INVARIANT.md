# PRESERVATION INVARIANT — DESIGN — 2026-12-01

Status: **DESIGN ONLY.** Nothing in this document is implemented, integrated, or
enforced. Any claim of enforcement before an implementation is built, invoked
through the production path, and independently verified would repeat the failure
this document exists to correct (see hygiene/INCIDENT-RECONSTRUCTION.md §6:
every historical incident occurred while attention-based rules were in force).

Trigger: P0 preservation incident, 2026-12-01 (operator standing order revoking
all deletion / pruning / cleanup / destructive-migration / automatic-eviction
authority estate-wide, same day). This design is the permanent engineering
correction that order demands: preservation as an executable invariant, not an
instruction competing for an agent's attention.

Babel bindings: Lane B1's authority register does not yet exist on disk
(~/workspace/babel/ contains no authority-register.jsonl as of 2026-12-01 ~13:30Z).
Every ontology binding in this document is therefore **UNKNOWN** and is written
as a placeholder (`binding: UNKNOWN`), never as an invented term. When B1 lands,
bindings are filled from the register; the invariant's semantics do not depend
on the names.

---

## 1. The invariant

> No destructive operation executes unless, at execution time, a deterministic
> gate has verified all six preconditions against evidence produced by parties
> other than the requester — and any missing, stale, or self-asserted evidence
> produces refusal, not a warning.

Destructive operation (scope): any operation that makes a unique object's
content unrecoverable from its current location — `rm`/`rmdir` unlink, trash
emptying, `git clean`, `git reset --hard` and the other ops on the AGENTS.md
forbidden list, Drive/rclone delete and overwrite, database DROP / VACUUM-into,
snapshot eviction, cache eviction of non-regenerable content, and destructive
migration steps. Read-only operations, and operations on objects proven
regenerable or proven duplicated (§3, check 2), are in scope of the gate but
pass it by evidence class, not by exemption.

Non-goals: the gate does not decide whether a deletion is *wise*. Authority
(check 4) is the operator's; the gate verifies that the authority presented is
real, scoped, and unexpired — it does not substitute its own judgement.

## 2. Gate interface — what a caller must present

A caller (agent lane, script, cron, hook, human shell via shim) presents a
**DestructionRequest**. The gate returns exactly one of `PERMIT` (with a
single-use permit token bound to the request digest) or `REFUSE` (with named
failed checks). There is no third outcome and no override flag.

```text
DestructionRequest {
  requester:        principal id + session/lease id        (who, under what lease)
  operation:        enum { Unlink, TrashEmpty, GitClean, GitResetHard,
                           DriveDelete, DriveOverwrite, DbDrop, Evict, Migrate }
  targets:          [ { path or remote id, expected_sha256, expected_bytes } ]
                    -- the EXACT object set; computed by the gate's own
                       inventory pass (§3.1), never trusted from the caller
  authority:        ScopedAuthority { grantor, scope_digest, expiry,
                                      signature }           (§3.4)
  preservation:     [ PreservationProof { object_digest, destination,
                       destination_verification_ref } ]     (§3.2, §3.3)
  postcondition:    PredicateId + parameters                (§3.5)
  idempotency_key:  sha256 of canonical request             (replay = same verdict)
}
```

Rules of the interface:
- The target list in the request is a *claim*. The gate re-derives the
  affected set itself (directory walk / git status / remote listing at
  execution time) and refuses on any set difference — this is the direct
  countermeasure to the snapshot manifest that counted enumerations as
  captures (Reconstruction §2/§4).
- A permit is bound to (request digest, target-set digest, authority digest),
  is single-use, and expires in minutes. Any change to the tree between permit
  and execution invalidates it (the gate re-checks the target-set digest at
  execution; mismatch = REFUSE, fail-closed on TOCTOU).
- Batch operations are one request per homogeneous authority scope; a batch
  containing one unverifiable object is refused whole, never partially
  executed. (Partial execution is how 12 of 13 deletion classes in the Dec 1
  clearing stayed honest while the 13th class went wrong silently.)

## 3. The six preconditions and their independent corroboration

A receipt must not establish its own correctness. Each check names the party
that produces the evidence and the **independent channel** that corroborates
it; the requester is never either party for its own request.

### 3.1 Exact pre-operation inventory
- Evidence: gate-generated inventory of the affected set — path, bytes,
  sha256 per object, taken at request time by the gate process itself.
- Corroboration: the inventory digest is committed to the Proof Ledger
  (§3.6) *before* execution; the postcondition check (§3.5) re-walks the
  same set afterwards. A caller-supplied inventory is accepted only as a
  cross-check and a mismatch is a refusal, not an edit.
- Refusal trigger: inventory cannot be completed (unreadable object, live
  churn during walk — the sitg failure shape), or caller set ≠ gate set.

### 3.2 Verified recoverable copy of every unique object
- Uniqueness is determined by content, not by path: an object is unique if
  its sha256 appears at no other location in the gate's copy index. Objects
  proven duplicated (same digest, independently read at a second location)
  or proven regenerable (build outputs with a verified rebuild receipt —
  the `target/` class) carry a lighter proof: the digest match itself.
- Evidence per unique object: a copy at a destination **outside the blast
  radius of the operation** (different tree for local ops; Drive or another
  host for estate-wide ops), with the copy's sha256 computed **by reading
  the destination**, not copied from the source manifest.
- Corroboration: the destination read is performed by the verifier component
  (§5), a separate process from the copier; its signed attestation (wsig)
  names (object digest, destination id, bytes, read-back digest, ts).
  This is the countermeasure to incidents H4/H5 (listing-level verification,
  checksum-less manifests): listing a file at a destination is not a copy;
  an uploader's own report is not verification.
- Refusal trigger: any unique object without a read-back-verified copy.
  "Copy in progress", "copy believed present", and "copy per manifest" are
  all missing evidence = refusal.

### 3.3 Independent destination verification
- Distinct from 3.2: 3.2 proves the bytes exist at the destination *now*;
  3.3 proves the destination is what it claims to be and will retain them —
  destination identity (account/folder id or host + path, resolved at
  verification time), retention class (not a staging area subject to its
  own eviction), and, for archive copies, a periodic restore-exercise
  receipt reference (an upload response is not proof of recoverability —
  PRAXIS × JANITOR §12 doctrine; a restore exercise is).
- Corroboration: destination identity is resolved through the connector /
  filesystem directly by the verifier, never from the request's strings;
  restore-exercise receipts are Proof Ledger records written by the
  exercise runner, a third party to both copier and requester.
- Refusal trigger: destination unverifiable, destination inside the
  operation's blast radius, or destination class = staging with no
  restore-exercise receipt on record (status UNKNOWN counts as missing).

### 3.4 Explicit scoped authority
- Evidence: a signed authority object (wsig, operator key or a delegated
  key with a verified delegation chain) whose scope digest covers exactly:
  operation class, target-set digest (§3.1), expiry, and a use count of 1.
- Corroboration: signature verified against the estate key registry at
  execution time; scope match is a digest equality check by the gate, not
  a textual judgement by the requesting agent. Standing orders (e.g. "Rust
  target/ dirs may be deleted") are representable only as pre-signed
  *class policies* whose class predicate the gate evaluates deterministically
  (path class + regenerability proof per object) — a prose standing order in
  a memory file is not machine authority and the gate must refuse to treat
  it as such. (The Dec 1 clearing's disclosed exceedances — cargo registry
  sources, node_modules, pnpm store — were all "the brief said last-resort";
  under the gate, a brief is not authority.)
- Refusal trigger: missing, expired, mis-scoped, or unverifiable authority;
  any target outside the scope digest. The 2026-12-01 revocation order is,
  in gate terms, the current state of the policy store: **no standing
  deletion authority exists**; every request needs its own scoped grant
  until the operator signs class policies.

### 3.5 Machine-enforced postcondition
- Evidence: a named deterministic predicate evaluated by the gate after
  execution: e.g. "target set absent; every non-target sibling digest
  unchanged; free-space delta within declared bound; snapshot/ledger trees
  byte-identical outside the target set." The predicate is selected in the
  request (PredicateId) from a fixed catalogue — callers cannot define
  their own.
- Corroboration: the post-state inventory is taken by the gate (same code
  path as §3.1) and compared against the pre-state inventory committed in
  §3.6; the comparison result, not an agent's summary, is what enters the
  receipt. A postcondition failure does not undo the operation (unlink is
  irreversible) — it fires the incident path: immediate ledger incident
  record, estate-wide deletion freeze flag set by the gate itself (not by
  an agent's decision), and the preservation copies (§3.2) become the
  restore source. This is why §3.2 copies must survive until the
  postcondition passes *and* a retention window closes.
- Refusal trigger (pre-execution): no catalogue predicate covers the
  operation class → the operation class is not yet permitted at all.

### 3.6 Proof Ledger receipt
- Evidence: a ledger entry written by the **gate** (not the requester)
  containing: request digest, inventory digest, per-check attestation
  references (§3.2 verifier signature, §3.3 destination resolution, §3.4
  authority digest), permit id, execution outcome, postcondition result.
- Corroboration — a receipt must not establish its own correctness: the
  entry's claims point at evidence held by other parties (verifier
  attestations, destination reads, the pre/post inventories whose digests
  any third party can recompute from the preserved copies and the surviving
  tree). The ledger's hash chain makes the *record* tamper-evident; the
  *truth* of the record is established by the recomputable digests, not by
  the chain. Additionally: the ledger itself must be alive — the gate
  checks ledger liveness (last-append ts within a policy bound, append
  round-trip probe) and **refuses all destructive operations while the
  ledger is silent**, which converts the 45-hour ledger gap
  (Reconstruction §7) from a silent governance failure into a hard stop.
- Refusal trigger: ledger append fails or liveness check fails = no permit.

## 4. Placement — where the gate sits

Defence in depth, ordered by how hard each layer is to bypass:

1. **Command-path shims (first line, precedent exists).** The estate already
   runs this shape for git: ~/workspace/bin/git (git-guard shim, built after
   the Oct 8 reset incident H1) intercepts destructive git ops at execution
   time. Extend the pattern: `rm`/`trash`/`rclone` shims on the agent PATH
   that exec the gate client before forwarding. Honest limit, stated as the
   shim's own doc states it: PATH shims bind cooperative callers; absolute
   paths bypass them. Shims are the tripwire, not the wall.
2. **Library/wrapper layer (the wall for estate code).** All estate tooling
   that deletes (JANITOR reclamation, disk campaigns, snapshot tooling,
   Drive offload scripts, factory cleanup) calls one Rust crate —
   `preservation-gate` (§5) — instead of unlinking directly. Code review +
   a CI grep for raw `remove_file`/`remove_dir_all`/`fs::remove` outside
   the crate makes the boundary auditable; a raw call found in review is a
   defect, the same status the estate already gives N+1 queries.
3. **Connector layer.** Drive deletions/overwrites go through the Drive
   connector; the gate client is invoked there with the remote inventory
   path (§3.1 via connector listing + read-back), so "delete-when-on-Drive"
   orders become: gate verifies the Drive copy by independent read-back
   *first*, then permits the local deletion — the Nov 30 keeper deletion
   would have passed this gate legitimately (its Drive copy was in fact
   md5-verified), while the doggystyle-class losses, which had no verified
   copy anywhere, would have been refused regardless of who asked.
4. **Kernel layer (future, optional).** eBPF-Jev-class enforcement (signal
   → deny at syscall point) is the only placement that binds non-cooperative
   callers; it is recorded here as a known direction, BLOCKED in this
   sandbox (bpf() EPERM per Lane S1), and the design does not depend on it.

Refusal semantics (all layers): refusal is a normal, cheap, logged outcome —
REFUSE with named checks, gate-written ledger record of the *attempt*, no
partial execution, no retry-with-less-evidence path, no agent-side appeal.
The only appeal is new evidence or new authority, presented as a new request.

## 5. Smallest Rust implementation shape (reuse before building)

One crate, `preservation-gate`, in the organelles workspace; a thin CLI
(`pgate`) the shims and scripts call; no daemon (Fossil Backoffice pattern:
short-lived process spawned by the operation, state in the maintained
stores). Components, each mapped to an existing estate part:

| Piece | Reuse | New code |
|---|---|---|
| Request/permit types, digest binding | serde + sha256 (estate-standard) | Request schema + canonical digest fn (~small) |
| Authority verification | `proof-ledger/rs/src/wsign.rs` (wsig1 verify) | Scope-digest equality check |
| Lease binding of permit to requester session | `organelles/crates/ref-lease-queue` (lease-id pattern, as used by the S8 governance loop) | Permit = lease with TTL + single-use flag |
| Policy evaluation (class policies, refusal rules) | `organelles/crates/ref-guards` (deterministic predicate kernel; taint/confine precedent: deterministic floor, learned components may only restrict) | The six-check evaluator as pure predicates over presented evidence |
| Inventory + read-back verifier | OS/DB natives: filesystem walk + sha256; sqlite3 read-only integrity for DB objects; Drive connector reads for remote | Walker + copy-index (digest → locations) maintenance |
| Ledger receipt + liveness probe | `~/ledger/ledger.py` append path (`append_locked`) via its write entry, or the proof-ledger crate where the gate needs in-process append | Liveness probe (append round-trip + last-ts bound) |
| Postcondition catalogue | Fixed predicate set in-crate | 3 predicates cover the incident classes: TreeDelta, FreeSpaceBound, SiblingDigestStable |

Deliberate exclusions: no new storage engine (copy index is a sqlite table
or a ledger projection), no LLM anywhere in the path (classification of an
object as "regenerable" is a deterministic predicate over path class +
rebuild receipt, never a model judgement), no per-operation human approval
(the operator signs *authority*, §3.4; the gate enforces it mechanically —
that is the Abolish operation's thesis applied to preservation).

Build/verify order (when authorised): (1) crate + six-check evaluator with
fixture tests per check, including the adversarial fixtures this incident
supplies — a manifest claiming captures its destination lacks (§3.1/§3.2
must refuse), a checksum-less archive manifest (H5), a silent ledger (§3.6
must refuse); (2) git-shim integration first (narrowest blast radius,
existing precedent); (3) JANITOR/disk-campaign call sites migrated;
(4) Drive connector path. Each step is TEST-VERIFIED only when its refusal
fixtures fail closed on the real production path — a gate that has never
refused a real request is DISCOVERED, not operational.

## 6. The current incident under this design (worked example)

- Keeper DB deletion (Nov 30): would **PERMIT** — verified Drive copy
  (read-back md5s), operator authority, postcondition (sig remains, counts
  reconciled at restore). Legitimate work is not blocked; it is evidenced.
  The one gap the gate would have caught: no ledger receipt existed —
  §3.6 forces the entry into existence as a precondition, closing the
  record-fragmentation failure (H2 shape) permanently.
- doggystyle / full-take disappearance: any gate-mediated deletion would
  **REFUSE** — no verified copy of the untracked bodies existed anywhere
  (§3.2), and the snapshot manifest's claim would fail §3.1's independent
  inventory. If the removal bypassed the gate entirely, §3.5's absence of
  any postcondition record plus the freeze-flag path is what converts a
  silent loss into an immediate incident — the difference between discovery
  at 12:56Z by an audit lane and discovery at execution time by the gate.
- Disk clearing (Dec 1): target/ classes pass on regenerability proof;
  the disclosed exceedance classes (cargo registry sources, node_modules,
  pnpm store) **REFUSE** without per-class signed policy — "last-resort in
  the brief" is not §3.4 authority.
- Snapshot creation itself is not destructive, but its manifest becomes a
  §3.2 evidence source for later deletions only if the gate's verifier
  read the destination — under this design the Dec 1 snapshot would have
  been usable for manualforge/target (verified) and worthless for
  doggystyle (correctly), instead of uniformly trusted.

## 7. Open items (all UNKNOWN until resolved)

- Ledger write path: `ledger.py` exposes `append_locked`/`cmd_write` in
  code; whether the production append route is currently healthy is
  inseparable from the §7 gap cause, which is UNKNOWN. The gate's liveness
  probe is designed against exactly this unknown.
- Copy index bootstrap: building the initial digest→locations index is a
  full-estate inventory (JANITOR v1 exists: 27,425 records, 25,836
  kind=unknown → preservation REQUIRED by default class until classified).
- Class policies: none are signed. Until the operator signs any, the gate's
  correct configuration is refuse-everything — which is also the current
  standing order, so design and policy agree today.
- Babel bindings: `binding: UNKNOWN` throughout (see header).
