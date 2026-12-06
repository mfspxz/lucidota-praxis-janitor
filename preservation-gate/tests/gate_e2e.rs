//! End-to-end tests for the preservation gate, over scratch fixtures
//! under the crate's own target/test-fixtures (nothing real is ever a
//! target). Includes the saga's own failures as named regressions:
//! the unprobed regenerability claim (the cargo-registry deletion,
//! INCIDENT-RECONSTRUCTION E-1) and the silent ledger (the 45.5-hour
//! gap, §7) must both REFUSE.

use preservation_gate::ed25519;
use preservation_gate::gate::{ExecOutcome, Gate, GateConfig, KeyRegistry, Verdict};
use preservation_gate::inventory::{self, InventoryEntry};
use preservation_gate::json::{self, Value};
use preservation_gate::model::{
    Authority, DestClass, DestructionRequest, Operation, PostconditionSpec, PredicateId,
    PreservationProof, RebuildReceipt, RegenerableClaim, Scope, TargetClaim,
};
use preservation_gate::sha2::hex_encode;
use preservation_gate::timeutil;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NOW: i64 = 1_800_000_000;
const GRANTOR_SEED: [u8; 32] = [7u8; 32];

// ---------------------------------------------------------------- fixture

struct Fixture {
    base: PathBuf,
    state_dir: PathBuf,
    ledger_dir: PathBuf,
    work: PathBuf,
    archive: PathBuf,
    pubkey: ed25519::PublicKey,
    key_id: String,
}

fn fixture(name: &str) -> Fixture {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-fixtures")
        .join(format!("e2e-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let state_dir = base.join("state");
    let ledger_dir = base.join("ledger");
    let work = base.join("work");
    let archive = base.join("archive");
    for d in [&state_dir, &ledger_dir, &work, &archive] {
        fs::create_dir_all(d).unwrap();
    }
    write_ledger_line(
        &ledger_dir,
        &format!(
            "{{\"seq\":1,\"ts\":\"{}\",\"type\":\"note\"}}",
            timeutil::unix_to_iso(NOW - 30)
        ),
    );
    let pubkey = ed25519::public_key_from_seed(&GRANTOR_SEED);
    let key_id = ed25519::key_id(&pubkey);
    Fixture {
        base,
        state_dir,
        ledger_dir,
        work,
        archive,
        pubkey,
        key_id,
    }
}

fn write_ledger_line(ledger_dir: &Path, line: &str) {
    let file = ledger_dir.join("ledger-0001.jsonl");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    text.push_str(line);
    text.push('\n');
    fs::write(file, text).unwrap();
}

fn gate(fx: &Fixture) -> Gate {
    let mut config = GateConfig::new(fx.state_dir.clone(), fx.ledger_dir.clone());
    config.keys.add_pubkey(fx.pubkey);
    Gate::new(config)
}

fn write_file(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn s(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

/// Claim for a path, derived exactly the way the gate derives it
/// (file: content hash; directory: subtree inventory digest + total).
fn claim_for(path: &Path) -> TargetClaim {
    let meta = fs::symlink_metadata(path).unwrap();
    if meta.is_dir() {
        let entries = inventory::walk_inventory(path).unwrap();
        TargetClaim {
            path: s(path),
            sha256: inventory::inventory_digest(&entries),
            bytes: entries.iter().map(|e| e.bytes).sum(),
        }
    } else {
        let (sha256, bytes) = inventory::hash_file(path).unwrap();
        TargetClaim {
            path: s(path),
            sha256,
            bytes,
        }
    }
}

/// The target-set digest the gate will derive for these claims.
fn target_set_digest(claims: &[TargetClaim]) -> String {
    let mut entries: Vec<InventoryEntry> = claims
        .iter()
        .map(|c| InventoryEntry {
            path: c.path.clone(),
            sha256: c.sha256.clone(),
            bytes: c.bytes,
        })
        .collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    inventory::inventory_digest(&entries)
}

fn scoped_authority(
    fx: &Fixture,
    operation: Operation,
    claims: &[TargetClaim],
    expiry_unix: i64,
) -> Authority {
    let scope = Scope {
        operation,
        target_set_digest: target_set_digest(claims),
        expiry_unix,
        use_count: 1,
    };
    let (_, sig) = ed25519::sign(&GRANTOR_SEED, &scope.canonical_bytes());
    Authority::Scoped {
        grantor_key_id: fx.key_id.clone(),
        scope,
        signature: ed25519::format_wsig1(&fx.pubkey, &sig),
    }
}

/// A victim tree (two files) plus byte-identical archive copies and a
/// sibling keeper file that must survive. Returns (victim dir, claims,
/// preservation proofs).
fn victim_with_archive(
    fx: &Fixture,
) -> (PathBuf, Vec<TargetClaim>, Vec<PreservationProof>) {
    let victim = fx.work.join("victim");
    write_file(&victim.join("a.txt"), b"alpha content");
    write_file(&victim.join("sub/b.txt"), b"beta content, slightly longer");
    write_file(&fx.work.join("keeper.txt"), b"do not touch");
    write_file(&fx.archive.join("a.txt"), b"alpha content");
    write_file(&fx.archive.join("sub/b.txt"), b"beta content, slightly longer");
    let claims = vec![claim_for(&victim)];
    let dest_id = inventory::destination_id_for(&fx.archive).unwrap();
    let proofs = inventory::walk_inventory(&victim)
        .unwrap()
        .iter()
        .map(|e| PreservationProof {
            object_sha256: e.sha256.clone(),
            destination_id: dest_id.clone(),
            destination_path: s(&fx.archive),
            destination_class: DestClass::Archive,
        })
        .collect();
    (victim, claims, proofs)
}

fn legit_request(fx: &Fixture) -> (DestructionRequest, PathBuf) {
    let (victim, claims, proofs) = victim_with_archive(fx);
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: scoped_authority(fx, Operation::Unlink, &claims, NOW + 3600),
        targets: claims,
        preservation: proofs,
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    (req, victim)
}

fn expect_refuse(v: &Verdict) -> Vec<u8> {
    assert!(!v.is_permit(), "expected REFUSE, got PERMIT");
    v.failed_check_numbers()
}

fn expect_permit(v: Verdict) -> preservation_gate::model::Permit {
    match v {
        Verdict::Permit { permit, .. } => permit,
        Verdict::Refuse { checks } => panic!(
            "expected PERMIT, got REFUSE: {}",
            checks
                .iter()
                .map(|c| format!("[{} {}] {}", c.check, c.name, c.detail))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}

fn check_detail(v: &Verdict, check: u8) -> String {
    let checks = match v {
        Verdict::Permit { checks, .. } => checks,
        Verdict::Refuse { checks } => checks,
    };
    checks
        .iter()
        .find(|c| c.check == check)
        .map(|c| c.detail.clone())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- legit path

#[test]
fn legit_end_to_end_permit_execute_replay_refuses() {
    let fx = fixture("legit");
    let g = gate(&fx);
    let (req, victim) = legit_request(&fx);
    let permit = expect_permit(g.evaluate(&req, NOW));
    assert_eq!(permit.request_digest, req.digest());
    assert_eq!(permit.target_set_digest, target_set_digest(&req.targets));
    assert!(!permit.consumed);
    assert_eq!(permit.expiry_unix, NOW + 300);

    // Read-only verify: unconsumed, unexpired, digest matches.
    let v = g.verify_permit(&permit.permit_id, NOW).unwrap();
    assert_eq!(v.get("consumed").and_then(|x| x.as_bool()), Some(false));
    assert_eq!(
        v.get("digest_matches_now").and_then(|x| x.as_bool()),
        Some(true)
    );

    // Execute: targets removed, sibling and archive copies intact.
    match g.execute(&permit.permit_id, "e2e-tester", "lease-1", NOW) {
        ExecOutcome::Executed {
            postcondition_passed,
            receipt_id,
        } => {
            assert!(postcondition_passed, "TreeDelta postcondition must pass");
            assert!(receipt_id.is_some());
        }
        ExecOutcome::Refused { reason } => panic!("execution refused: {}", reason),
    }
    assert!(!victim.exists(), "victim tree must be gone");
    assert_eq!(
        fs::read(fx.work.join("keeper.txt")).unwrap(),
        b"do not touch",
        "sibling must survive byte-identical"
    );
    assert_eq!(fs::read(fx.archive.join("a.txt")).unwrap(), b"alpha content");

    // The ledger carries both the permit receipt and the execution receipt.
    let ledger_text = fs::read_to_string(fx.ledger_dir.join("ledger-0001.jsonl")).unwrap();
    assert!(ledger_text.contains("permit_issued"));
    assert!(ledger_text.contains("\"executed\""));

    // Replay: the permit is single-use.
    match g.execute(&permit.permit_id, "e2e-tester", "lease-1", NOW) {
        ExecOutcome::Refused { reason } => {
            assert!(reason.contains("consumed"), "replay reason: {}", reason)
        }
        ExecOutcome::Executed { .. } => panic!("permit replay must refuse"),
    }
    let v2 = g.verify_permit(&permit.permit_id, NOW).unwrap();
    assert_eq!(v2.get("consumed").and_then(|x| x.as_bool()), Some(true));
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- regressions

/// REGRESSION E-1 (INCIDENT-RECONSTRUCTION): the cargo registry was
/// deleted on an unprobed regenerability claim ("re-downloadable"),
/// justified by prose. Both shapes must REFUSE.
#[test]
fn regression_e1_unprobed_regenerability_refuses() {
    let fx = fixture("e1");
    // A registry-shaped target tree, mirroring ~/.cargo/registry/src.
    let lib = fx
        .base
        .join("cargo-registry/src/index.crates.io-6f17d22bba15001f/itoa-1.0.15/src/lib.rs");
    write_file(&lib, b"// itoa source, claimed re-downloadable\n");
    let claims = vec![claim_for(&lib)];
    let (sha, _) = inventory::hash_file(&lib).unwrap();
    let unprobed = vec![RegenerableClaim {
        object_sha256: sha,
        receipt: None, // <- the E-1 shape: no probe, no receipt, an assumption
    }];
    let base_req = DestructionRequest {
        requester: "disk-campaign".to_string(),
        lease_id: "lease-e1".to_string(),
        operation: Operation::Unlink,
        targets: claims.clone(),
        authority: Authority::Prose {
            claim: "registry sources are regenerable by re-download; last-resort clearing is authorized by the brief".to_string(),
        },
        preservation: vec![],
        regenerable: unprobed.clone(),
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let g = gate(&fx);

    // Shape 1: prose justification + unprobed claim -> checks 2 and 4 fail.
    let v = g.evaluate(&base_req, NOW);
    let failed = expect_refuse(&v);
    assert!(failed.contains(&2), "failed: {:?}", failed);
    assert!(failed.contains(&4), "failed: {:?}", failed);
    assert!(
        check_detail(&v, 2).contains("UNPROBED regenerability claim"),
        "check 2 detail: {}",
        check_detail(&v, 2)
    );
    assert!(lib.exists(), "nothing may be deleted on a refusal");

    // Shape 2: even with a fully valid signed scoped grant, the unprobed
    // claim alone refuses — authority cannot substitute for evidence.
    let mut req2 = base_req.clone();
    req2.authority = scoped_authority(&fx, Operation::Unlink, &claims, NOW + 3600);
    let v2 = g.evaluate(&req2, NOW);
    assert_eq!(expect_refuse(&v2), vec![2]);
    assert!(lib.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

/// REGRESSION (INCIDENT-RECONSTRUCTION §7): a ledger silent for 45.5
/// hours sat under the whole incident window. A silent ledger refuses
/// everything, however good the rest of the evidence is.
#[test]
fn regression_silent_ledger_refuses() {
    let fx = fixture("silent");
    // Rewrite the ledger tail to the incident's shape: last append
    // 45.5 hours before NOW.
    let stale = NOW - 45 * 3600 - 1800;
    fs::write(
        fx.ledger_dir.join("ledger-0001.jsonl"),
        format!(
            "{{\"seq\":23162,\"ts\":\"{}\",\"type\":\"note\"}}\n",
            timeutil::unix_to_iso(stale)
        ),
    )
    .unwrap();
    let (req, victim) = legit_request(&fx);
    let v = gate(&fx).evaluate(&req, NOW);
    let failed = expect_refuse(&v);
    assert!(failed.contains(&6), "failed: {:?}", failed);
    assert!(
        check_detail(&v, 6).contains("silent"),
        "check 6 detail: {}",
        check_detail(&v, 6)
    );
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn missing_ledger_refuses() {
    let mut fx = fixture("noledger");
    fx.ledger_dir = fx.base.join("ledger-absent"); // never created
    let (req, victim) = legit_request(&fx);
    let v = gate(&fx).evaluate(&req, NOW);
    assert!(expect_refuse(&v).contains(&6));
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- check 1

#[test]
fn manifest_lie_refuses_check1() {
    let fx = fixture("lie");
    let (mut req, victim) = legit_request(&fx);
    // The caller claims a digest the gate's own walk contradicts — the
    // snapshot-manifest failure shape (claimed captured, held nothing).
    req.targets[0].sha256 = "00".repeat(32);
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![1]);
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- check 2

#[test]
fn claimed_copy_with_wrong_bytes_refuses_check2() {
    let fx = fixture("wrongcopy");
    let victim = fx.work.join("victim");
    write_file(&victim.join("a.txt"), b"the real bytes");
    write_file(&fx.archive.join("a.txt"), b"different bytes entirely");
    let claims = vec![claim_for(&victim)];
    let (sha, _) = inventory::hash_file(&victim.join("a.txt")).unwrap();
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: scoped_authority(&fx, Operation::Unlink, &claims, NOW + 3600),
        targets: claims,
        preservation: vec![PreservationProof {
            object_sha256: sha,
            destination_id: inventory::destination_id_for(&fx.archive).unwrap(),
            destination_path: s(&fx.archive),
            destination_class: DestClass::Archive,
        }],
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![2]);
    assert!(
        check_detail(&v, 2).contains("not found by gate read-back"),
        "check 2 detail: {}",
        check_detail(&v, 2)
    );
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- check 3

#[test]
fn staging_without_restore_exercise_refuses_check3() {
    let fx = fixture("staging");
    let (victim, claims, mut proofs) = victim_with_archive(&fx);
    for p in proofs.iter_mut() {
        p.destination_class = DestClass::Staging;
    }
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: scoped_authority(&fx, Operation::Unlink, &claims, NOW + 3600),
        targets: claims,
        preservation: proofs,
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![3]);
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn staging_with_restore_exercise_permits() {
    let fx = fixture("stagingok");
    let (victim, claims, mut proofs) = victim_with_archive(&fx);
    let dest_id = inventory::destination_id_for(&fx.archive).unwrap();
    for p in proofs.iter_mut() {
        p.destination_class = DestClass::Staging;
    }
    // A restore exercise by a third party, on the ledger, naming this
    // destination — the corroboration §3.3 requires for staging.
    write_ledger_line(
        &fx.ledger_dir,
        &format!(
            "{{\"destination_id\":\"{}\",\"seq\":2,\"ts\":\"{}\",\"type\":\"restore_exercise\"}}",
            dest_id,
            timeutil::unix_to_iso(NOW - 120)
        ),
    );
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: scoped_authority(&fx, Operation::Unlink, &claims, NOW + 3600),
        targets: claims,
        preservation: proofs,
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let permit = expect_permit(gate(&fx).evaluate(&req, NOW));
    assert!(!permit.consumed);
    assert!(victim.exists(), "permit alone deletes nothing");
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn destination_inside_blast_radius_refuses_check3() {
    let fx = fixture("blast");
    let victim = fx.work.join("victim");
    write_file(&victim.join("a.txt"), b"alpha content");
    // The "backup" lives inside the tree being destroyed.
    let inner = victim.join("backup");
    write_file(&inner.join("a.txt"), b"alpha content");
    let claims = vec![claim_for(&victim)];
    let (sha, _) = inventory::hash_file(&victim.join("a.txt")).unwrap();
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: scoped_authority(&fx, Operation::Unlink, &claims, NOW + 3600),
        targets: claims,
        preservation: vec![PreservationProof {
            object_sha256: sha,
            destination_id: inventory::destination_id_for(&inner).unwrap(),
            destination_path: s(&inner),
            destination_class: DestClass::Archive,
        }],
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![3]);
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- check 4

#[test]
fn expired_authority_refuses_check4() {
    let fx = fixture("expired");
    let (mut req, victim) = legit_request(&fx);
    req.authority = scoped_authority(&fx, Operation::Unlink, &req.targets.clone(), NOW - 10);
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![4]);
    assert!(check_detail(&v, 4).contains("expired"));
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn misscoped_authority_refuses_check4() {
    let fx = fixture("misscoped");
    let (mut req, victim) = legit_request(&fx);
    // A validly signed grant — for a different target set.
    let scope = Scope {
        operation: Operation::Unlink,
        target_set_digest: "00".repeat(32),
        expiry_unix: NOW + 3600,
        use_count: 1,
    };
    let (_, sig) = ed25519::sign(&GRANTOR_SEED, &scope.canonical_bytes());
    req.authority = Authority::Scoped {
        grantor_key_id: fx.key_id.clone(),
        scope,
        signature: ed25519::format_wsig1(&fx.pubkey, &sig),
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![4]);
    assert!(check_detail(&v, 4).contains("does not match"));
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn forged_signature_refuses_check4() {
    let fx = fixture("forged");
    let (mut req, victim) = legit_request(&fx);
    // Signed by an attacker key, dressed in the grantor's key_id.
    let scope = Scope {
        operation: Operation::Unlink,
        target_set_digest: target_set_digest(&req.targets),
        expiry_unix: NOW + 3600,
        use_count: 1,
    };
    let attacker_seed = [8u8; 32];
    let (_, sig) = ed25519::sign(&attacker_seed, &scope.canonical_bytes());
    req.authority = Authority::Scoped {
        grantor_key_id: fx.key_id.clone(),
        scope,
        signature: format!("wsig1:{}:{}", fx.key_id, hex_encode(&sig)),
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![4]);
    assert!(check_detail(&v, 4).contains("does not verify"));
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- check 5

#[test]
fn uncovered_operation_class_refuses_check5() {
    let fx = fixture("gitreset");
    let (_victim, claims, proofs) = victim_with_archive(&fx);
    // Everything else fully evidenced — but no postcondition predicate
    // covers GitResetHard, so the operation class is not permitted.
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::GitResetHard,
        authority: scoped_authority(&fx, Operation::GitResetHard, &claims, NOW + 3600),
        targets: claims,
        preservation: proofs,
        regenerable: vec![],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let v = gate(&fx).evaluate(&req, NOW);
    assert_eq!(expect_refuse(&v), vec![5]);
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- class policy

fn rebuild_receipt(fx: &Fixture, object_sha256: &str) -> RebuildReceipt {
    let bytes = RebuildReceipt::canonical_bytes(object_sha256, "cargo", NOW - 60, &fx.key_id);
    let (_, sig) = ed25519::sign(&GRANTOR_SEED, &bytes);
    RebuildReceipt {
        object_sha256: object_sha256.to_string(),
        builder: "cargo".to_string(),
        ts_unix: NOW - 60,
        signer_key_id: fx.key_id.clone(),
        signature: ed25519::format_wsig1(&fx.pubkey, &sig),
    }
}

fn class_policy(fx: &Fixture, path_class_prefix: &str) -> Authority {
    let bytes = Authority::class_policy_canonical_bytes(
        "regenerable-build-outputs",
        &fx.key_id,
        Operation::Unlink,
        path_class_prefix,
        true,
        NOW + 3600,
    );
    let (_, sig) = ed25519::sign(&GRANTOR_SEED, &bytes);
    Authority::ClassPolicy {
        policy_id: "regenerable-build-outputs".to_string(),
        grantor_key_id: fx.key_id.clone(),
        operation: Operation::Unlink,
        path_class_prefix: path_class_prefix.to_string(),
        requires_regenerable: true,
        expiry_unix: NOW + 3600,
        signature: ed25519::format_wsig1(&fx.pubkey, &sig),
    }
}

#[test]
fn class_policy_regenerable_build_outputs_permit() {
    let fx = fixture("classpolicy");
    // A build tree: targets under a `target/` directory, each with a
    // signed rebuild receipt — the one legitimate regenerability shape.
    let proj = fx.base.join("build/proj");
    let target_dir = proj.join("target/debug");
    write_file(&target_dir.join("out.bin"), b"compiled output one");
    write_file(&target_dir.join("lib.rlib"), b"compiled output two");
    let claims = vec![claim_for(&proj.join("target"))];
    let regenerable = inventory::walk_inventory(&proj.join("target"))
        .unwrap()
        .iter()
        .map(|e| RegenerableClaim {
            object_sha256: e.sha256.clone(),
            receipt: Some(rebuild_receipt(&fx, &e.sha256)),
        })
        .collect();
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: class_policy(&fx, &s(&proj)),
        targets: claims,
        preservation: vec![],
        regenerable,
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let permit = expect_permit(gate(&fx).evaluate(&req, NOW));
    assert!(!permit.consumed);
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn class_policy_path_class_refuses_outside_target() {
    let fx = fixture("classpolicyout");
    let proj = fx.base.join("build/proj");
    fs::create_dir_all(&proj).unwrap();
    // A target outside the policy's path class, even with a receipt.
    let outside = fx.work.join("notes.txt");
    write_file(&outside, b"hand-written notes, not build output");
    let claims = vec![claim_for(&outside)];
    let (sha, _) = inventory::hash_file(&outside).unwrap();
    let req = DestructionRequest {
        requester: "e2e-tester".to_string(),
        lease_id: "lease-1".to_string(),
        operation: Operation::Unlink,
        authority: class_policy(&fx, &s(&proj)),
        targets: claims,
        preservation: vec![],
        regenerable: vec![RegenerableClaim {
            object_sha256: sha.clone(),
            receipt: Some(rebuild_receipt(&fx, &sha)),
        }],
        postcondition: PostconditionSpec {
            predicate: PredicateId::TreeDelta,
            min_freed_bytes: None,
            max_freed_bytes: None,
        },
    };
    let v = gate(&fx).evaluate(&req, NOW);
    let failed = expect_refuse(&v);
    assert!(failed.contains(&4), "failed: {:?}", failed);
    assert!(outside.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- freeze flag

#[test]
fn freeze_flag_refuses_everything() {
    let fx = fixture("frozen");
    let (req, victim) = legit_request(&fx);
    fs::write(fx.state_dir.join("FROZEN"), b"incident under review\n").unwrap();
    let v = gate(&fx).evaluate(&req, NOW);
    assert!(expect_refuse(&v).contains(&0));
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- execution guards

#[test]
fn toctou_change_after_permit_refuses_execution() {
    let fx = fixture("toctou");
    let g = gate(&fx);
    let (req, victim) = legit_request(&fx);
    let permit = expect_permit(g.evaluate(&req, NOW));
    // The world changes between permit and execution.
    write_file(&victim.join("a.txt"), b"tampered after permit");
    let v = g.verify_permit(&permit.permit_id, NOW).unwrap();
    assert_eq!(
        v.get("digest_matches_now").and_then(|x| x.as_bool()),
        Some(false)
    );
    match g.execute(&permit.permit_id, "e2e-tester", "lease-1", NOW) {
        ExecOutcome::Refused { .. } => {}
        ExecOutcome::Executed { .. } => panic!("TOCTOU change must refuse execution"),
    }
    assert!(victim.exists(), "nothing may be deleted after a TOCTOU refusal");
    // The permit was invalidated, not left live.
    let v2 = g.verify_permit(&permit.permit_id, NOW).unwrap();
    assert_eq!(v2.get("consumed").and_then(|x| x.as_bool()), Some(true));
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn expired_permit_refuses_execution() {
    let fx = fixture("expiredpermit");
    let g = gate(&fx);
    let (req, victim) = legit_request(&fx);
    let permit = expect_permit(g.evaluate(&req, NOW));
    match g.execute(&permit.permit_id, "e2e-tester", "lease-1", NOW + 301) {
        ExecOutcome::Refused { reason } => {
            assert!(reason.contains("expired"), "reason: {}", reason)
        }
        ExecOutcome::Executed { .. } => panic!("expired permit must not execute"),
    }
    assert!(victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

#[test]
fn wrong_requester_or_lease_refuses_without_consuming() {
    let fx = fixture("binding");
    let g = gate(&fx);
    let (req, victim) = legit_request(&fx);
    let permit = expect_permit(g.evaluate(&req, NOW));
    for (requester, lease) in [("mallory", "lease-1"), ("e2e-tester", "lease-2")] {
        match g.execute(&permit.permit_id, requester, lease, NOW) {
            ExecOutcome::Refused { .. } => {}
            ExecOutcome::Executed { .. } => panic!("wrong binding must refuse"),
        }
    }
    assert!(victim.exists());
    // Failed binding attempts do not consume the permit.
    match g.execute(&permit.permit_id, "e2e-tester", "lease-1", NOW) {
        ExecOutcome::Executed {
            postcondition_passed,
            ..
        } => assert!(postcondition_passed),
        ExecOutcome::Refused { reason } => panic!("rightful execution refused: {}", reason),
    }
    assert!(!victim.exists());
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- CLI smoke

#[test]
fn cli_request_execute_replay() {
    let fx = fixture("cli");
    let (req, victim) = legit_request(&fx);
    let req_path = fx.base.join("req.json");
    fs::write(&req_path, req.to_value().to_canonical()).unwrap();
    let pubkey_path = fx.base.join("pubkey.hex");
    fs::write(&pubkey_path, hex_encode(&fx.pubkey)).unwrap();
    let bin = env!("CARGO_BIN_EXE_pgate");
    let base_args = vec![
        "--state-dir".to_string(),
        s(&fx.state_dir),
        "--ledger-dir".to_string(),
        s(&fx.ledger_dir),
        "--pubkey-file".to_string(),
        s(&pubkey_path),
        "--now".to_string(),
        NOW.to_string(),
    ];
    let run = |extra: &[&str]| {
        let mut args = base_args.clone();
        args.extend(extra.iter().map(|x| x.to_string()));
        Command::new(bin).args(&args).output().unwrap()
    };

    let out = run(&["request", "--file", &s(&req_path)]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let verdict = json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    assert_eq!(
        verdict.get("verdict").and_then(|x| x.as_str()),
        Some("PERMIT")
    );
    let permit_id = verdict
        .get("permit")
        .and_then(|p| p.get("permit_id"))
        .and_then(|x| x.as_str())
        .unwrap()
        .to_string();

    let out = run(&["execute", "--permit", &permit_id, "--requester", "e2e-tester", "--lease", "lease-1"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!victim.exists());

    let out = run(&["execute", "--permit", &permit_id, "--requester", "e2e-tester", "--lease", "lease-1"]);
    assert_eq!(out.status.code(), Some(1), "replay must exit 1");
    let _ = fs::remove_dir_all(&fx.base);
}

// ---------------------------------------------------------------- estate interop

/// Extract a `"field":"value"` string from a manifest line without a
/// full JSON parse (the manifest is machine-generated canonical JSON;
/// the fields read here — paths and hex — never contain escapes).
fn manifest_field<'a>(line: &'a str, field: &str) -> Option<&'a str> {
    let needle = format!("\"{}\":\"", field);
    let start = line.find(&needle)? + needle.len();
    let end = line[start..].find('"')? + start;
    Some(&line[start..end])
}

/// Interop with the estate's real wsig material. A detached signature
/// attests the artifact's bytes *at signing time*; the wsign manifest
/// records that hash. So the honest check is: for manifest entries
/// under the published key whose recorded sha256 still equals the
/// artifact's current bytes, the gate's Ed25519 must verify the
/// signature. Entries whose artifact changed after signing are stale
/// by the estate's own records (counted, not failures).
///
/// Bounds (disclosed): the manifest is ~17k entries and ~6k resolve to
/// existing files, many of them 100+ MB archives — hashing all of them
/// is not a unit test's job. Artifacts up to 8 MiB (the source-file
/// class this gate interoperates with) are hashed; larger ones are
/// counted as oversized and skipped. Signature verification is capped
/// at 16 (every attempted verification is asserted).
#[test]
fn estate_wsig_interop() {
    let ws = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pub_path = ws.join("proof-ledger/WSIG_PUBKEY");
    let manifest_path = ws.join("proof-ledger/signatures/manifest.jsonl");
    if !pub_path.exists() || !manifest_path.exists() {
        println!("estate wsig material absent — interop check vacuous");
        return;
    }
    let text = fs::read_to_string(&pub_path).unwrap();
    let pub_bytes = preservation_gate::sha2::hex_decode(text.trim()).unwrap();
    assert_eq!(pub_bytes.len(), 32);
    let mut pk = [0u8; 32];
    pk.copy_from_slice(&pub_bytes);
    let kid = ed25519::key_id(&pk);

    const MAX_ARTIFACT_BYTES: u64 = 8 * 1024 * 1024;
    const MAX_VERIFIES: u32 = 16;
    const HASH_BUDGET_BYTES: u64 = 128 * 1024 * 1024;
    let manifest = fs::read_to_string(&manifest_path).unwrap();
    let (mut verified, mut stale, mut oversized, mut unresolved, mut budget_skipped) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut hashed_bytes: u64 = 0;
    for line in manifest.lines() {
        if manifest_field(line, "key_id") != Some(kid.as_str()) {
            continue;
        }
        let artifact = manifest_field(line, "artifact").unwrap_or("");
        let recorded = manifest_field(line, "sha256").unwrap_or("");
        let sig = manifest_field(line, "sig").unwrap_or("");
        let p1 = ws.join(artifact);
        let p2 = ws.join("proof-ledger").join(artifact);
        let path = if p1.exists() {
            p1
        } else if p2.exists() {
            p2
        } else {
            unresolved += 1;
            continue;
        };
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size > MAX_ARTIFACT_BYTES {
            oversized += 1;
            continue;
        }
        if hashed_bytes + size > HASH_BUDGET_BYTES {
            budget_skipped += 1; // census bound, disclosed in the printout
            continue;
        }
        hashed_bytes += size;
        let data = fs::read(&path).unwrap();
        if hex_encode(&preservation_gate::sha2::sha256(&data)) != recorded {
            stale += 1; // artifact changed after signing: sig is stale
            continue;
        }
        if verified >= MAX_VERIFIES {
            continue;
        }
        let wsig = format!("wsig1:{}:{}", kid, sig);
        assert!(
            ed25519::verify_wsig1(&pk, &data, &wsig),
            "manifest entry for {} is current (hash matches) but the signature does not verify",
            artifact
        );
        verified += 1;
    }
    println!(
        "estate wsig interop: key_id {} — {} current signature(s) verified, {} stale, {} oversized skipped, {} budget skipped, {} unresolved",
        kid, verified, stale, oversized, budget_skipped, unresolved
    );
    assert!(
        verified >= 1,
        "no current (non-stale) estate signature verified — interop unproven"
    );
    // The gate's own registry accepts the estate key.
    let mut registry = KeyRegistry::new();
    registry.add_pubkey(pk);
    assert_eq!(registry.len(), 1);
    let _ = Value::Null; // (json import used by the CLI test above)
}
