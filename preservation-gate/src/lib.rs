//! preservation-gate: the deterministic preservation gate designed in
//! ~/workspace/praxis-janitor/PRESERVATION-INVARIANT.md.
//!
//! A caller presents a DestructionRequest; the gate returns exactly one
//! of PERMIT (a single-use permit token bound to the request digest,
//! the gate-derived target-set digest, and the authority digest) or
//! REFUSE (with the failed preconditions named). The six preconditions,
//! each corroborated by evidence from a party other than the requester:
//!
//! 1. Exact pre-operation inventory — gate-derived, never caller-trusted.
//! 2. Verified recoverable copy of every unique object — gate read-back,
//!    duplication by digest match, or a *signed* rebuild receipt for
//!    regenerability. Unprobed regenerability claims refuse.
//! 3. Independent destination verification — gate-resolved identity,
//!    outside the blast radius, staging destinations need a
//!    restore-exercise receipt on the ledger.
//! 4. Explicit scoped authority — wsig1 (Ed25519) signed scoped grant or
//!    signed class policy, verified against the estate key registry.
//!    Prose is not authority.
//! 5. Machine-enforced postcondition — a fixed predicate catalogue;
//!    operation classes with no covering predicate are not permitted.
//! 6. Proof Ledger receipt + liveness — the gate writes the receipt;
//!    a silent ledger refuses everything.
//!
//! Zero dependencies: builds offline with an empty cargo registry.

pub mod ed25519;
pub mod gate;
pub mod inventory;
pub mod json;
pub mod ledger;
pub mod model;
pub mod sha2;
pub mod telemetry;
pub mod timeutil;

pub use gate::{CheckOutcome, ExecOutcome, Gate, GateConfig, KeyRegistry, Verdict};
pub use model::{
    Authority, DestructionRequest, DestClass, Operation, Permit, PostconditionSpec, PredicateId,
    PreservationProof, RebuildReceipt, RegenerableClaim, Scope, TargetClaim,
};
