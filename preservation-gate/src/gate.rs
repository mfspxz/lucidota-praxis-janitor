//! The gate: six precondition evaluators (§3.1–§3.6), permit issuance
//! and single-use execution.
//!
//! Fail-closed throughout: any missing, stale, or self-asserted evidence
//! produces REFUSE with the failed checks named. There is no override
//! flag and no third outcome (§1, §2).

use crate::ed25519;
use crate::inventory::{self, CopyIndex, InventoryEntry};
use crate::json::Value;
use crate::ledger::{self, LedgerSink};
use crate::model::*;
use crate::sha2::{hex_encode, sha256_hex};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

// ---------------------------------------------------------------- keys

/// The estate key registry (§3.4 corroboration: signatures are verified
/// against registered keys, resolved by key_id — never against a key the
/// requester supplies inline).
#[derive(Debug, Default, Clone)]
pub struct KeyRegistry {
    keys: BTreeMap<String, ed25519::PublicKey>,
}

impl KeyRegistry {
    pub fn new() -> KeyRegistry {
        KeyRegistry::default()
    }

    pub fn add_pubkey(&mut self, pubkey: ed25519::PublicKey) {
        let kid = ed25519::key_id(&pubkey);
        self.keys.insert(kid, pubkey);
    }

    pub fn add_pubkey_hex(&mut self, hex: &str) -> Result<String, String> {
        let bytes = crate::sha2::hex_decode(hex)?;
        if bytes.len() != 32 {
            return Err("public key is not 32 bytes".to_string());
        }
        let mut pk = [0u8; 32];
        pk.copy_from_slice(&bytes);
        let kid = ed25519::key_id(&pk);
        self.keys.insert(kid.clone(), pk);
        Ok(kid)
    }

    pub fn get(&self, key_id: &str) -> Option<&ed25519::PublicKey> {
        self.keys.get(key_id)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

// ---------------------------------------------------------------- config

#[derive(Debug, Clone)]
pub struct GateConfig {
    /// Gate state: permit store + freeze flag.
    pub state_dir: PathBuf,
    /// Proof Ledger directory (probe is read-only; receipts append here).
    pub ledger_dir: PathBuf,
    /// Liveness policy bound: last-append age beyond this = silent.
    pub ledger_max_age_secs: i64,
    /// Permit lifetime (design: minutes).
    pub permit_ttl_secs: i64,
    /// Restore-exercise receipts older than this do not corroborate (§3.3).
    pub restore_exercise_max_age_secs: i64,
    /// Extra roots for the copy index (estate trees in production).
    pub copy_index_roots: Vec<PathBuf>,
    pub keys: KeyRegistry,
}

impl GateConfig {
    pub fn new(state_dir: PathBuf, ledger_dir: PathBuf) -> GateConfig {
        GateConfig {
            state_dir,
            ledger_dir,
            ledger_max_age_secs: 7200,
            permit_ttl_secs: 300,
            restore_exercise_max_age_secs: 30 * 86400,
            copy_index_roots: Vec::new(),
            keys: KeyRegistry::new(),
        }
    }
}

// ---------------------------------------------------------------- outcomes

#[derive(Debug, Clone)]
pub struct CheckOutcome {
    /// 1..=6 for the six preconditions; 0 for gate-level refusals
    /// (freeze flag, permit-store failure).
    pub check: u8,
    pub name: &'static str,
    pub passed: bool,
    pub detail: String,
    /// References to evidence held by other parties (verifier
    /// attestations, ledger seq, destination resolutions) — the receipt
    /// points at these; it never establishes its own correctness.
    pub attestations: Vec<String>,
}

impl CheckOutcome {
    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("check".to_string(), Value::u64(self.check as u64)),
            ("detail".to_string(), Value::string(&self.detail)),
            ("name".to_string(), Value::string(self.name)),
            ("passed".to_string(), Value::Bool(self.passed)),
            (
                "attestations".to_string(),
                Value::Arr(
                    self.attestations
                        .iter()
                        .map(|a| Value::string(a))
                        .collect(),
                ),
            ),
        ])
    }
}

#[derive(Debug)]
pub enum Verdict {
    Permit {
        permit: Permit,
        checks: Vec<CheckOutcome>,
        receipt_id: String,
    },
    Refuse {
        checks: Vec<CheckOutcome>,
    },
}

impl Verdict {
    pub fn is_permit(&self) -> bool {
        matches!(self, Verdict::Permit { .. })
    }

    pub fn failed_check_numbers(&self) -> Vec<u8> {
        let checks = match self {
            Verdict::Permit { checks, .. } => checks,
            Verdict::Refuse { checks } => checks,
        };
        checks.iter().filter(|c| !c.passed).map(|c| c.check).collect()
    }

    pub fn to_value(&self, request_digest: &str) -> Value {
        match self {
            Verdict::Permit {
                permit,
                checks,
                receipt_id,
            } => Value::obj(vec![
                (
                    "checks".to_string(),
                    Value::Arr(checks.iter().map(|c| c.to_value()).collect()),
                ),
                ("permit".to_string(), permit.to_value()),
                ("receipt_id".to_string(), Value::string(receipt_id)),
                ("request_digest".to_string(), Value::string(request_digest)),
                ("verdict".to_string(), Value::string("PERMIT")),
            ]),
            Verdict::Refuse { checks } => Value::obj(vec![
                (
                    "checks".to_string(),
                    Value::Arr(checks.iter().map(|c| c.to_value()).collect()),
                ),
                ("request_digest".to_string(), Value::string(request_digest)),
                ("verdict".to_string(), Value::string("REFUSE")),
            ]),
        }
    }
}

#[derive(Debug)]
pub enum ExecOutcome {
    Executed {
        postcondition_passed: bool,
        receipt_id: Option<String>,
    },
    Refused {
        reason: String,
    },
}

// ---------------------------------------------------------------- gate

pub struct Gate {
    pub config: GateConfig,
}

/// Per-object preservation evidence established by check 2.
#[derive(Debug, Clone, PartialEq, Eq)]
enum EvidenceClass {
    Copied { destination_id: String },
    Duplicated { location: String },
    Regenerable,
}

impl Gate {
    pub fn new(config: GateConfig) -> Gate {
        Gate { config }
    }

    fn freeze_path(&self) -> PathBuf {
        self.config.state_dir.join("FROZEN")
    }

    fn permits_dir(&self) -> PathBuf {
        self.config.state_dir.join("permits")
    }

    fn permit_path(&self, permit_id: &str) -> PathBuf {
        self.permits_dir().join(format!("{}.json", permit_id))
    }

    pub fn is_frozen(&self) -> bool {
        self.freeze_path().exists()
    }

    // ------------------------------------------------------------ evaluate

    /// Evaluate a DestructionRequest. Returns PERMIT (single-use,
    /// digest-bound, stored) or REFUSE with named failed checks.
    pub fn evaluate(&self, req: &DestructionRequest, now: i64) -> Verdict {
        let request_digest = req.digest();

        // Freeze flag (§3.5 incident path): while set, everything refuses.
        if self.is_frozen() {
            let checks = vec![CheckOutcome {
                check: 0,
                name: "freeze",
                passed: false,
                detail: "estate deletion freeze in effect (set by a prior postcondition failure); operator must clear the gate FROZEN flag after incident review".to_string(),
                attestations: vec![],
            }];
            self.record_attempt(req, &request_digest, &checks, None, now);
            return Verdict::Refuse { checks };
        }

        // ---- Check 1: exact pre-operation inventory (§3.1)
        let (check1, gate_inventory, target_set_digest) = self.check_inventory(req);

        // ---- Check 2: verified recoverable copy of every unique object (§3.2)
        let (check2, evidence) = self.check_copies(req, &gate_inventory);

        // ---- Check 3: independent destination verification (§3.3)
        let check3 = self.check_destinations(req, now);

        // ---- Check 4: explicit scoped authority (§3.4)
        let check4 = self.check_authority(req, &target_set_digest, &evidence, now);

        // ---- Check 5: postcondition catalogue coverage (§3.5, pre-execution)
        let check5 = self.check_catalogue(req);

        // ---- Check 6: ledger liveness (§3.6)
        let probe = ledger::probe_liveness(
            &self.config.ledger_dir,
            self.config.ledger_max_age_secs,
            now,
        );
        let check6 = CheckOutcome {
            check: 6,
            name: "ledger_receipt_and_liveness",
            passed: probe.alive,
            detail: probe.reason.clone(),
            attestations: probe
                .last_seq
                .map(|s| format!("ledger_last_seq:{}", s))
                .into_iter()
                .collect(),
        };

        let mut checks = vec![check1, check2, check3, check4, check5, check6];
        let all_passed = checks.iter().all(|c| c.passed);

        if !all_passed {
            self.record_attempt(req, &request_digest, &checks, Some(&gate_inventory), now);
            return Verdict::Refuse { checks };
        }

        // All six preconditions hold. Issue the permit — but only once
        // the gate's own receipt is durably in the ledger (§3.6 refusal
        // trigger: ledger append fails = no permit).
        let authority_digest = req.authority.digest();
        let permit_id = self.new_permit_id(&request_digest, &target_set_digest, &authority_digest, now);
        let permit = Permit {
            permit_id: permit_id.clone(),
            request_digest: request_digest.clone(),
            target_set_digest: target_set_digest.clone(),
            authority_digest,
            requester: req.requester.clone(),
            lease_id: req.lease_id.clone(),
            operation: req.operation,
            issued_unix: now,
            expiry_unix: now + self.config.permit_ttl_secs,
            consumed: false,
        };
        let receipt_fields = self.receipt_fields(
            req,
            &request_digest,
            &gate_inventory,
            &checks,
            "permit_issued",
            Some(&permit_id),
        );
        let sink = LedgerSink::new(self.config.ledger_dir.clone());
        match sink.append_receipt(receipt_fields, now) {
            Ok(receipt_id) => {
                // Persist the permit record (permit + request + pre-state
                // inventories for the TOCTOU re-check and postcondition).
                if let Err(e) = self.store_permit_record(&permit, req, &gate_inventory) {
                    let mut checks2 = checks.clone();
                    checks2.push(CheckOutcome {
                        check: 0,
                        name: "permit_store",
                        passed: false,
                        detail: format!("permit record could not be stored: {}", e),
                        attestations: vec![],
                    });
                    return Verdict::Refuse { checks: checks2 };
                }
                Verdict::Permit {
                    permit,
                    checks,
                    receipt_id,
                }
            }
            Err(e) => {
                // Fail closed: no receipt, no permit.
                let mut checks2 = checks.clone();
                if let Some(c6) = checks2.iter_mut().find(|c| c.check == 6) {
                    c6.passed = false;
                    c6.detail = format!("ledger receipt append failed: {}", e);
                }
                checks = checks2;
                self.record_attempt(req, &request_digest, &checks, Some(&gate_inventory), now);
                Verdict::Refuse { checks }
            }
        }
    }

    // ------------------------------------------------------------ check 1

    /// Derive the target set at claim granularity. A claim naming a
    /// directory binds to (path, subtree inventory digest, total bytes);
    /// a claim naming a file binds to (path, sha256, bytes). Returns
    /// (per-file gate inventory, claim-granularity entries, target-set
    /// digest, failures). Used identically by check 1, permit
    /// verification, and the execution TOCTOU re-check — one code path,
    /// so the digest means the same thing at every stage.
    fn derive_target_set(
        &self,
        req: &DestructionRequest,
    ) -> (
        Vec<InventoryEntry>,
        Vec<InventoryEntry>,
        String,
        Vec<String>,
    ) {
        let mut failures: Vec<String> = Vec::new();
        let mut files: Vec<InventoryEntry> = Vec::new();
        let mut set_entries: Vec<InventoryEntry> = Vec::new();
        let mut seen_claims: Vec<String> = Vec::new();
        for claim in &req.targets {
            if seen_claims.contains(&claim.path) {
                continue;
            }
            seen_claims.push(claim.path.clone());
            let p = PathBuf::from(&claim.path);
            let meta = match fs::symlink_metadata(&p) {
                Ok(m) => m,
                Err(e) => {
                    failures.push(format!(
                        "target {} cannot be stat'ed: {}",
                        claim.path, e
                    ));
                    continue;
                }
            };
            if meta.is_symlink() {
                failures.push(format!(
                    "target {} is a symlink — the gate inventories objects, not links",
                    claim.path
                ));
                continue;
            }
            if meta.is_dir() {
                match inventory::walk_inventory(&p) {
                    Ok(entries) => {
                        let total: u64 = entries.iter().map(|e| e.bytes).sum();
                        set_entries.push(InventoryEntry {
                            path: claim.path.clone(),
                            sha256: inventory::inventory_digest(&entries),
                            bytes: total,
                        });
                        files.extend(entries);
                    }
                    Err(e) => failures.push(e),
                }
            } else if meta.is_file() {
                match inventory::hash_file(&p) {
                    Ok((sha256, bytes)) => {
                        set_entries.push(InventoryEntry {
                            path: claim.path.clone(),
                            sha256: sha256.clone(),
                            bytes,
                        });
                        files.push(InventoryEntry {
                            path: claim.path.clone(),
                            sha256,
                            bytes,
                        });
                    }
                    Err(e) => failures.push(e),
                }
            } else {
                failures.push(format!(
                    "target {} is a special file — not inventoriable",
                    claim.path
                ));
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path && a.sha256 == b.sha256);
        set_entries.sort_by(|a, b| a.path.cmp(&b.path));
        let digest = inventory::inventory_digest(&set_entries);
        (files, set_entries, digest, failures)
    }

    fn check_inventory(
        &self,
        req: &DestructionRequest,
    ) -> (CheckOutcome, Vec<InventoryEntry>, String) {
        let (gate_inventory, set_entries, digest, mut failures) = self.derive_target_set(req);

        // Caller set vs gate set: exact equality at claim granularity.
        let claim_set: Vec<(String, String, u64)> = {
            let mut v: Vec<(String, String, u64)> = req
                .targets
                .iter()
                .map(|t| (t.path.clone(), t.sha256.clone(), t.bytes))
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let gate_set: Vec<(String, String, u64)> = set_entries
            .iter()
            .map(|e| (e.path.clone(), e.sha256.clone(), e.bytes))
            .collect();
        if claim_set != gate_set {
            let missing: Vec<String> = claim_set
                .iter()
                .filter(|c| !gate_set.contains(c))
                .map(|c| c.0.clone())
                .collect();
            let extra: Vec<String> = gate_set
                .iter()
                .filter(|g| !claim_set.contains(g))
                .map(|g| g.0.clone())
                .collect();
            if !missing.is_empty() {
                failures.push(format!(
                    "caller-claimed objects not found as claimed (absent or digest/bytes differ): {}",
                    missing.join(", ")
                ));
            }
            if !extra.is_empty() {
                failures.push(format!(
                    "gate inventory found objects the caller did not claim (set difference): {}",
                    extra.join(", ")
                ));
            }
        }
        let passed = failures.is_empty();
        (
            CheckOutcome {
                check: 1,
                name: "exact_pre_operation_inventory",
                passed,
                detail: if passed {
                    format!(
                        "gate inventory: {} file(s) in {} claimed target(s), set equals caller claim",
                        gate_inventory.len(),
                        set_entries.len()
                    )
                } else {
                    failures.join("; ")
                },
                attestations: vec![format!("inventory_digest:{}", digest)],
            },
            gate_inventory,
            digest,
        )
    }

    // ------------------------------------------------------------ check 2

    fn check_copies(
        &self,
        req: &DestructionRequest,
        gate_inventory: &[InventoryEntry],
    ) -> (CheckOutcome, BTreeMap<String, EvidenceClass>) {
        let mut failures: Vec<String> = Vec::new();
        let mut attestations: Vec<String> = Vec::new();
        let mut evidence: BTreeMap<String, EvidenceClass> = BTreeMap::new();

        // Copy index roots: the named destinations plus configured roots.
        // The gate reads and hashes these itself — that read IS the
        // read-back verification (§3.2), performed by the verifier
        // (this process), not by whoever claims to have copied.
        let mut roots: Vec<PathBuf> = self.config.copy_index_roots.clone();
        for proof in &req.preservation {
            let p = PathBuf::from(&proof.destination_path);
            if !roots.contains(&p) {
                roots.push(p);
            }
        }
        let index = match CopyIndex::build(&roots) {
            Ok(i) => i,
            Err(e) => {
                return (
                    CheckOutcome {
                        check: 2,
                        name: "verified_recoverable_copy",
                        passed: false,
                        detail: format!("copy index could not be built: {}", e),
                        attestations: vec![],
                    },
                    evidence,
                )
            }
        };
        let blast_radius: Vec<String> = req.targets.iter().map(|t| t.path.clone()).collect();

        for entry in gate_inventory {
            let digest = entry.sha256.as_str();
            if evidence.contains_key(digest) {
                continue;
            }
            // (a) Claimed preservation copy, proven by gate read-back.
            let mut established: Option<EvidenceClass> = None;
            let mut proof_failure: Option<String> = None;
            if let Some(proof) = req.preservation.iter().find(|p| p.object_sha256 == digest) {
                let dest = PathBuf::from(&proof.destination_path);
                let found = index
                    .locations
                    .get(digest)
                    .map(|locs| {
                        locs.iter()
                            .any(|loc| inventory::is_within(loc, &proof.destination_path))
                    })
                    .unwrap_or(false);
                if found && dest.exists() {
                    established = Some(EvidenceClass::Copied {
                        destination_id: proof.destination_id.clone(),
                    });
                    attestations.push(format!(
                        "verifier_readback:{}@{}",
                        digest, proof.destination_id
                    ));
                } else {
                    proof_failure = Some(format!(
                        "claimed copy of {} at {} not found by gate read-back (destination holds different or no bytes)",
                        digest, proof.destination_path
                    ));
                }
            }
            // (b) Regenerability: only a signed rebuild receipt counts.
            if established.is_none() {
                if let Some(claim) = req.regenerable.iter().find(|r| r.object_sha256 == digest) {
                    match &claim.receipt {
                        Some(receipt) => {
                            if self.verify_rebuild_receipt(receipt, digest) && is_build_output_path(&entry.path) {
                                established = Some(EvidenceClass::Regenerable);
                                attestations.push(format!("rebuild_receipt:{}", digest));
                            } else {
                                proof_failure = Some(format!(
                                    "rebuild receipt for {} invalid (signature, signer, or path class)",
                                    digest
                                ));
                            }
                        }
                        None => {
                            proof_failure = Some(format!(
                                "UNPROBED regenerability claim for {}: no signed rebuild receipt presented — an assumption of regenerability is not evidence",
                                digest
                            ));
                        }
                    }
                }
            }
            // (c) Duplication: same digest independently read elsewhere
            // outside the blast radius — the digest match itself is the
            // proof (§3.2, lighter proof class).
            if established.is_none() {
                let outside = index.locations_outside(digest, &blast_radius);
                if let Some(loc) = outside.first() {
                    established = Some(EvidenceClass::Duplicated {
                        location: loc.to_string(),
                    });
                    attestations.push(format!("duplicate_read:{}@{}", digest, loc));
                }
            }
            match established {
                Some(class) => {
                    evidence.insert(digest.to_string(), class);
                }
                None => {
                    failures.push(
                        proof_failure.unwrap_or_else(|| {
                            format!("unique object {} has no verified copy, duplicate, or signed rebuild receipt", digest)
                        }),
                    );
                }
            }
        }
        let passed = failures.is_empty();
        (
            CheckOutcome {
                check: 2,
                name: "verified_recoverable_copy",
                passed,
                detail: if passed {
                    format!(
                        "every unique object has gate-verified preservation evidence ({} object(s))",
                        evidence.len()
                    )
                } else {
                    failures.join("; ")
                },
                attestations,
            },
            evidence,
        )
    }

    fn verify_rebuild_receipt(&self, receipt: &RebuildReceipt, digest: &str) -> bool {
        if receipt.object_sha256 != digest {
            return false;
        }
        let pubkey = match self.config.keys.get(&receipt.signer_key_id) {
            Some(k) => k,
            None => return false,
        };
        let bytes = RebuildReceipt::canonical_bytes(
            &receipt.object_sha256,
            &receipt.builder,
            receipt.ts_unix,
            &receipt.signer_key_id,
        );
        ed25519::verify_wsig1(pubkey, &bytes, &receipt.signature)
    }

    // ------------------------------------------------------------ check 3

    fn check_destinations(&self, req: &DestructionRequest, now: i64) -> CheckOutcome {
        let mut failures: Vec<String> = Vec::new();
        let mut attestations: Vec<String> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for proof in &req.preservation {
            if seen.contains(&proof.destination_id) {
                continue;
            }
            seen.push(proof.destination_id.clone());
            let dest = PathBuf::from(&proof.destination_path);
            // Identity resolved by the gate, never from request strings.
            let resolved_id = match inventory::destination_id_for(&dest) {
                Ok(id) => id,
                Err(e) => {
                    failures.push(format!(
                        "destination {} unresolvable: {}",
                        proof.destination_path, e
                    ));
                    continue;
                }
            };
            if resolved_id != proof.destination_id {
                failures.push(format!(
                    "destination id mismatch for {}: claimed {}, gate resolved {}",
                    proof.destination_path, proof.destination_id, resolved_id
                ));
                continue;
            }
            let canon = match fs::canonicalize(&dest) {
                Ok(c) => c.to_string_lossy().to_string(),
                Err(_) => continue,
            };
            // Outside the blast radius, in both directions.
            for target in &req.targets {
                let tcanon = fs::canonicalize(&target.path)
                    .map(|c| c.to_string_lossy().to_string())
                    .unwrap_or_else(|_| target.path.clone());
                if inventory::is_within(&canon, &tcanon) || inventory::is_within(&tcanon, &canon)
                {
                    failures.push(format!(
                        "destination {} is inside the operation's blast radius ({})",
                        proof.destination_path, target.path
                    ));
                }
            }
            // Retention class: a staging destination needs a
            // restore-exercise receipt on the ledger (third-party
            // record); an upload response is not proof of recoverability.
            if proof.destination_class == DestClass::Staging {
                match ledger::find_restore_exercise(&self.config.ledger_dir, &proof.destination_id)
                {
                    Some(ts) if now - ts <= self.config.restore_exercise_max_age_secs => {
                        attestations.push(format!(
                            "restore_exercise:{}@{}",
                            proof.destination_id, ts
                        ));
                    }
                    _ => failures.push(format!(
                        "staging destination {} has no restore-exercise receipt on record (UNKNOWN counts as missing)",
                        proof.destination_path
                    )),
                }
            } else {
                attestations.push(format!("destination_resolved:{}", proof.destination_id));
            }
        }
        let passed = failures.is_empty();
        CheckOutcome {
            check: 3,
            name: "independent_destination_verification",
            passed,
            detail: if passed {
                format!("{} destination(s) resolved and verified by the gate", seen.len())
            } else {
                failures.join("; ")
            },
            attestations,
        }
    }

    // ------------------------------------------------------------ check 4

    fn check_authority(
        &self,
        req: &DestructionRequest,
        target_set_digest: &str,
        evidence: &BTreeMap<String, EvidenceClass>,
        now: i64,
    ) -> CheckOutcome {
        let fail = |detail: String| CheckOutcome {
            check: 4,
            name: "explicit_scoped_authority",
            passed: false,
            detail,
            attestations: vec![],
        };
        match &req.authority {
            Authority::Prose { claim } => fail(format!(
                "prose is not machine authority: \"{}\" — a brief, memory file, or quoted order cannot authorize destruction (§3.4)",
                claim
            )),
            Authority::Scoped {
                grantor_key_id,
                scope,
                signature,
            } => {
                let pubkey = match self.config.keys.get(grantor_key_id) {
                    Some(k) => k,
                    None => {
                        return fail(format!(
                            "grantor key {} not in the estate key registry",
                            grantor_key_id
                        ))
                    }
                };
                let (kid, _sig) = match ed25519::parse_wsig1(signature) {
                    Ok(parsed) => parsed,
                    Err(e) => return fail(format!("authority signature unparseable: {}", e)),
                };
                if kid != *grantor_key_id {
                    return fail("authority signature key_id does not match grantor".to_string());
                }
                if !ed25519::verify_wsig1(pubkey, &scope.canonical_bytes(), signature) {
                    return fail(
                        "authority signature does not verify against the registered grantor key"
                            .to_string(),
                    );
                }
                if scope.operation != req.operation {
                    return fail(format!(
                        "authority scope covers operation {}, request is {}",
                        scope.operation.as_str(),
                        req.operation.as_str()
                    ));
                }
                if scope.target_set_digest != target_set_digest {
                    return fail(
                        "authority scope target-set digest does not match the gate-derived target set (mis-scoped or stale grant)".to_string(),
                    );
                }
                if scope.expiry_unix <= now {
                    return fail(format!(
                        "authority expired at {} (now {})",
                        scope.expiry_unix, now
                    ));
                }
                if scope.use_count != 1 {
                    return fail(format!(
                        "authority use_count is {} — scoped grants must be single-use",
                        scope.use_count
                    ));
                }
                CheckOutcome {
                    check: 4,
                    name: "explicit_scoped_authority",
                    passed: true,
                    detail: format!(
                        "signed scoped grant by {} verified; scope digest covers exactly this target set",
                        grantor_key_id
                    ),
                    attestations: vec![format!("authority_digest:{}", req.authority.digest())],
                }
            }
            Authority::ClassPolicy {
                policy_id,
                grantor_key_id,
                operation,
                path_class_prefix,
                requires_regenerable,
                expiry_unix,
                signature,
            } => {
                let pubkey = match self.config.keys.get(grantor_key_id) {
                    Some(k) => k,
                    None => {
                        return fail(format!(
                            "policy grantor key {} not in the estate key registry",
                            grantor_key_id
                        ))
                    }
                };
                let bytes = Authority::class_policy_canonical_bytes(
                    policy_id,
                    grantor_key_id,
                    *operation,
                    path_class_prefix,
                    *requires_regenerable,
                    *expiry_unix,
                );
                if !ed25519::verify_wsig1(pubkey, &bytes, signature) {
                    return fail(format!(
                        "class policy {} signature does not verify",
                        policy_id
                    ));
                }
                if *operation != req.operation {
                    return fail(format!(
                        "class policy covers operation {}, request is {}",
                        operation.as_str(),
                        req.operation.as_str()
                    ));
                }
                if *expiry_unix <= now {
                    return fail(format!("class policy {} expired", policy_id));
                }
                for target in &req.targets {
                    if !target.path.starts_with(path_class_prefix.as_str()) {
                        return fail(format!(
                            "target {} is outside class policy path class {}",
                            target.path, path_class_prefix
                        ));
                    }
                }
                if *requires_regenerable {
                    for (digest, class) in evidence {
                        if *class != EvidenceClass::Regenerable {
                            return fail(format!(
                                "class policy {} requires regenerability proof for every object; {} was preserved by another evidence class",
                                policy_id, digest
                            ));
                        }
                    }
                    if evidence.is_empty() {
                        return fail(
                            "class policy requires regenerability but no object evidence was established".to_string(),
                        );
                    }
                }
                CheckOutcome {
                    check: 4,
                    name: "explicit_scoped_authority",
                    passed: true,
                    detail: format!(
                        "signed class policy {} verified; all targets inside its path class",
                        policy_id
                    ),
                    attestations: vec![format!("authority_digest:{}", req.authority.digest())],
                }
            }
        }
    }

    // ------------------------------------------------------------ check 5

    fn check_catalogue(&self, req: &DestructionRequest) -> CheckOutcome {
        let fail = |detail: String| CheckOutcome {
            check: 5,
            name: "machine_enforced_postcondition",
            passed: false,
            detail,
            attestations: vec![],
        };
        if !req.operation.is_local_removal() {
            return fail(format!(
                "no catalogue predicate covers operation class {} — the operation class is not permitted at all (§3.5)",
                req.operation.as_str()
            ));
        }
        if req.postcondition.predicate == PredicateId::FreeSpaceBound {
            match (req.postcondition.min_freed_bytes, req.postcondition.max_freed_bytes) {
                (Some(min), Some(max)) if min <= max => {}
                _ => {
                    return fail(
                        "FreeSpaceBound requires min_freed_bytes and max_freed_bytes with min <= max"
                            .to_string(),
                    )
                }
            }
        }
        CheckOutcome {
            check: 5,
            name: "machine_enforced_postcondition",
            passed: true,
            detail: format!(
                "predicate {} covers operation {}",
                req.postcondition.predicate.as_str(),
                req.operation.as_str()
            ),
            attestations: vec![format!(
                "predicate:{}",
                req.postcondition.predicate.as_str()
            )],
        }
    }

    // ------------------------------------------------------------ receipts

    fn receipt_fields(
        &self,
        req: &DestructionRequest,
        request_digest: &str,
        gate_inventory: &[InventoryEntry],
        checks: &[CheckOutcome],
        event: &str,
        permit_id: Option<&str>,
    ) -> Vec<(String, Value)> {
        let mut fields = vec![
            ("event".to_string(), Value::string(event)),
            ("request_digest".to_string(), Value::string(request_digest)),
            (
                "inventory_digest".to_string(),
                Value::string(&inventory::inventory_digest(gate_inventory)),
            ),
            ("operation".to_string(), Value::string(req.operation.as_str())),
            ("requester".to_string(), Value::string(&req.requester)),
            (
                "checks".to_string(),
                Value::Arr(checks.iter().map(|c| c.to_value()).collect()),
            ),
        ];
        if let Some(pid) = permit_id {
            fields.push(("permit_id".to_string(), Value::string(pid)));
        }
        fields
    }

    fn record_attempt(
        &self,
        req: &DestructionRequest,
        request_digest: &str,
        checks: &[CheckOutcome],
        gate_inventory: Option<&[InventoryEntry]>,
        now: i64,
    ) {
        // Best-effort record of the attempt (§4: refusal is a logged
        // outcome). A refusal does not need the receipt to be valid —
        // it is the safe direction — so append errors are swallowed
        // here and only here.
        let empty: &[InventoryEntry] = &[];
        let inv = gate_inventory.unwrap_or(empty);
        let fields = self.receipt_fields(req, request_digest, inv, checks, "refused", None);
        let sink = LedgerSink::new(self.config.ledger_dir.clone());
        let _ = sink.append_receipt(fields, now);
    }

    fn new_permit_id(
        &self,
        request_digest: &str,
        target_set_digest: &str,
        authority_digest: &str,
        now: i64,
    ) -> String {
        let mut entropy = [0u8; 16];
        let filled = fs::File::open("/dev/urandom")
            .and_then(|mut f| {
                use std::io::Read;
                f.read_exact(&mut entropy)
            })
            .is_ok();
        if !filled {
            let mix = (now as u64) ^ (std::process::id() as u64).rotate_left(32);
            entropy[..8].copy_from_slice(&mix.to_le_bytes());
            entropy[8..].copy_from_slice(&now.to_le_bytes());
        }
        sha256_hex(
            format!(
                "{}:{}:{}:{}:{}",
                request_digest,
                target_set_digest,
                authority_digest,
                now,
                hex_encode(&entropy)
            )
            .as_bytes(),
        )
    }

    // ------------------------------------------------------------ permit store

    fn store_permit_record(
        &self,
        permit: &Permit,
        req: &DestructionRequest,
        gate_inventory: &[InventoryEntry],
    ) -> Result<(), String> {
        fs::create_dir_all(self.permits_dir())
            .map_err(|e| format!("cannot create permit store: {}", e))?;
        // Pre-state scope inventory for the postcondition (§3.5): taken
        // by the gate now, compared after execution.
        let (scope_mode, scope) = self.capture_scope(req, gate_inventory);
        let record = Value::obj(vec![
            ("permit".to_string(), permit.to_value()),
            ("request".to_string(), req.to_value()),
            (
                "inventory".to_string(),
                Value::Arr(gate_inventory.iter().map(|e| e.to_value()).collect()),
            ),
            (
                "scope".to_string(),
                Value::Arr(scope.iter().map(|e| e.to_value()).collect()),
            ),
            ("scope_mode".to_string(), Value::string(scope_mode)),
        ]);
        let path = self.permit_path(&permit.permit_id);
        let mut tmp = path.clone();
        tmp.set_extension("json.tmp");
        fs::write(&tmp, record.to_canonical())
            .map_err(|e| format!("cannot write permit record: {}", e))?;
        fs::rename(&tmp, &path).map_err(|e| format!("cannot commit permit record: {}", e))?;
        Ok(())
    }

    fn load_permit_record(&self, permit_id: &str) -> Result<Value, String> {
        let path = self.permit_path(permit_id);
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read permit {}: {}", permit_id, e))?;
        crate::json::parse(&text).map_err(|e| format!("permit record corrupt: {}", e))
    }

    fn save_permit_record(&self, permit_id: &str, record: &Value) -> Result<(), String> {
        let path = self.permit_path(permit_id);
        let mut tmp = path.clone();
        tmp.set_extension("json.tmp");
        fs::write(&tmp, record.to_canonical())
            .map_err(|e| format!("cannot write permit record: {}", e))?;
        fs::rename(&tmp, &path).map_err(|e| format!("cannot commit permit record: {}", e))?;
        Ok(())
    }

    /// Capture the watched scope for a postcondition: the parent
    /// directories of the targets. TreeDelta watches them recursively;
    /// SiblingDigestStable watches only immediate entries (sibling
    /// directories appear as named placeholders, their contents are out
    /// of scope — that is the defined weaker predicate).
    fn capture_scope(
        &self,
        req: &DestructionRequest,
        _gate_inventory: &[InventoryEntry],
    ) -> (&'static str, Vec<InventoryEntry>) {
        let mut parents: Vec<PathBuf> = Vec::new();
        for target in &req.targets {
            let p = PathBuf::from(&target.path);
            if let Some(parent) = p.parent() {
                let parent = parent.to_path_buf();
                if !parents.contains(&parent) {
                    parents.push(parent);
                }
            }
        }
        match req.postcondition.predicate {
            PredicateId::TreeDelta => {
                let mut scope = Vec::new();
                for parent in &parents {
                    if let Ok(mut entries) = inventory::walk_inventory(parent) {
                        scope.append(&mut entries);
                    }
                }
                scope.sort_by(|a, b| a.path.cmp(&b.path));
                ("recursive", scope)
            }
            PredicateId::SiblingDigestStable => {
                let mut scope = Vec::new();
                for parent in &parents {
                    if let Ok(rd) = fs::read_dir(parent) {
                        let mut children: Vec<PathBuf> =
                            rd.flatten().map(|e| e.path()).collect();
                        children.sort();
                        for child in children {
                            let meta = match fs::symlink_metadata(&child) {
                                Ok(m) => m,
                                Err(_) => continue,
                            };
                            if meta.is_file() {
                                if let Ok((sha256, bytes)) = inventory::hash_file(&child) {
                                    scope.push(InventoryEntry {
                                        path: child.to_string_lossy().to_string(),
                                        sha256,
                                        bytes,
                                    });
                                }
                            } else if meta.is_dir() {
                                scope.push(InventoryEntry {
                                    path: format!("{}/", child.to_string_lossy()),
                                    sha256: "dir".to_string(),
                                    bytes: 0,
                                });
                            }
                        }
                    }
                }
                scope.sort_by(|a, b| a.path.cmp(&b.path));
                ("immediate", scope)
            }
            PredicateId::FreeSpaceBound => ("none", Vec::new()),
        }
    }

    // ------------------------------------------------------------ verify (read-only)

    /// Read-only permit inspection: binding, expiry, consumption, and a
    /// fresh TOCTOU digest comparison — without consuming the permit.
    pub fn verify_permit(&self, permit_id: &str, now: i64) -> Result<Value, String> {
        let record = self.load_permit_record(permit_id)?;
        let permit = Permit::from_value(record.get("permit").ok_or("record lacks permit")?)?;
        let req = DestructionRequest::from_value(
            record.get("request").ok_or("record lacks request")?,
        )?;
        // Recompute the current target-set digest without consuming,
        // through the same derivation check 1 uses.
        let (_files, _set_entries, current_digest, failures) = self.derive_target_set(&req);
        let missing = !failures.is_empty();
        Ok(Value::obj(vec![
            ("consumed".to_string(), Value::Bool(permit.consumed)),
            (
                "digest_matches_now".to_string(),
                Value::Bool(!missing && current_digest == permit.target_set_digest),
            ),
            ("expired".to_string(), Value::Bool(now > permit.expiry_unix)),
            ("permit".to_string(), permit.to_value()),
            (
                "targets_present".to_string(),
                Value::Bool(!missing),
            ),
        ]))
    }

    // ------------------------------------------------------------ execute

    /// Consume a permit and execute the operation. Re-derives the
    /// target set at execution time (TOCTOU, §2): any change since
    /// issuance invalidates the permit and refuses.
    pub fn execute(
        &self,
        permit_id: &str,
        requester: &str,
        lease_id: &str,
        now: i64,
    ) -> ExecOutcome {
        let refuse = |reason: String| ExecOutcome::Refused { reason };
        if self.is_frozen() {
            return refuse(
                "estate deletion freeze in effect — execution refused".to_string(),
            );
        }
        let mut record = match self.load_permit_record(permit_id) {
            Ok(r) => r,
            Err(e) => return refuse(e),
        };
        let permit = match Permit::from_value(record.get("permit").unwrap_or(&Value::Null)) {
            Ok(p) => p,
            Err(e) => return refuse(format!("permit record corrupt: {}", e)),
        };
        if permit.consumed {
            return refuse(format!(
                "permit {} already consumed — permits are single-use; replay refuses",
                permit_id
            ));
        }
        if now > permit.expiry_unix {
            return refuse(format!(
                "permit {} expired at {} (now {})",
                permit_id, permit.expiry_unix, now
            ));
        }
        if permit.requester != requester || permit.lease_id != lease_id {
            return refuse(
                "permit is bound to a different requester/lease (ref-lease-queue binding)"
                    .to_string(),
            );
        }
        let req = match DestructionRequest::from_value(record.get("request").unwrap_or(&Value::Null))
        {
            Ok(r) => r,
            Err(e) => return refuse(format!("stored request corrupt: {}", e)),
        };
        if !req.operation.is_local_removal() {
            return refuse("stored operation is not a local removal".to_string());
        }

        // TOCTOU re-check: re-derive the target set exactly as check 1.
        let (_c, current_inventory, current_digest) = self.check_inventory(&req);
        if current_digest != permit.target_set_digest {
            // Invalidate the permit so it cannot be retried against a
            // changed tree, and record the incident.
            let _ = self.mark_consumed(&mut record, &permit, "invalidated_toctou");
            let sink = LedgerSink::new(self.config.ledger_dir.clone());
            let _ = sink.append_receipt(
                vec![
                    ("event".to_string(), Value::string("execution_refused_toctou")),
                    ("permit_id".to_string(), Value::string(permit_id)),
                    (
                        "request_digest".to_string(),
                        Value::string(&permit.request_digest),
                    ),
                ],
                now,
            );
            return refuse(format!(
                "target set changed since permit issuance (digest {} != {}) — permit invalidated, execution refused",
                current_digest, permit.target_set_digest
            ));
        }

        // Consume BEFORE unlinking: a crash mid-operation must not
        // leave a replayable permit.
        if let Err(e) = self.mark_consumed(&mut record, &permit, "executing") {
            return refuse(format!("could not consume permit: {}", e));
        }

        // Execute the removal over the claimed roots.
        let mut roots: Vec<String> = Vec::new();
        for claim in &req.targets {
            if !roots.contains(&claim.path) {
                roots.push(claim.path.clone());
            }
        }
        // Roots may name individual files inside a directory target as
        // separate claims; remove deepest paths first, and only roots
        // that are not contained in another root.
        roots.sort_by(|a, b| b.len().cmp(&a.len()));
        let mut exec_error: Option<String> = None;
        for root in &roots {
            let contained = roots
                .iter()
                .any(|other| other != root && inventory::is_within(root, other));
            if contained {
                continue;
            }
            let p = PathBuf::from(root);
            let result = match fs::symlink_metadata(&p) {
                Ok(meta) if meta.is_dir() => fs::remove_dir_all(&p),
                Ok(_) => fs::remove_file(&p),
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                exec_error = Some(format!("failed to remove {}: {}", root, e));
                break;
            }
        }
        if let Some(e) = exec_error {
            let _ = self.set_freeze();
            let sink = LedgerSink::new(self.config.ledger_dir.clone());
            let _ = sink.append_receipt(
                vec![
                    ("event".to_string(), Value::string("execution_failed_incident")),
                    ("permit_id".to_string(), Value::string(permit_id)),
                    ("error".to_string(), Value::string(&e)),
                ],
                now,
            );
            return ExecOutcome::Executed {
                postcondition_passed: false,
                receipt_id: None,
            };
        }

        // Postcondition (§3.5): gate-taken post-state vs committed pre-state.
        let pre_scope = parse_entries(record.get("scope"));
        let pre_inventory = parse_entries(record.get("inventory"));
        let scope_mode = record
            .get("scope_mode")
            .and_then(|v| v.as_str())
            .unwrap_or("none")
            .to_string();
        let (_mode, post_scope) = self.capture_scope(&req, &current_inventory);
        // Every claimed root must be gone (remove_file / remove_dir_all
        // remove the root itself, not just its contents).
        let targets_absent = roots.iter().all(|r| {
            let p = PathBuf::from(r);
            fs::symlink_metadata(&p).is_err()
        });
        let freed: u64 = pre_inventory.iter().map(|e| e.bytes).sum();
        let post_ok = evaluate_postcondition(
            &req.postcondition,
            &pre_inventory,
            &pre_scope,
            &post_scope,
            scope_mode == "recursive" || scope_mode == "immediate",
            targets_absent,
            freed,
        );

        let sink = LedgerSink::new(self.config.ledger_dir.clone());
        let receipt_id = sink
            .append_receipt(
                vec![
                    ("event".to_string(), Value::string("executed")),
                    ("permit_id".to_string(), Value::string(permit_id)),
                    (
                        "request_digest".to_string(),
                        Value::string(&permit.request_digest),
                    ),
                    (
                        "postcondition".to_string(),
                        Value::string(if post_ok { "pass" } else { "FAIL" }),
                    ),
                    (
                        "predicate".to_string(),
                        Value::string(req.postcondition.predicate.as_str()),
                    ),
                ],
                now,
            )
            .ok();
        if !post_ok {
            // Incident path (§3.5): ledger incident record + the gate
            // itself sets the estate-wide freeze flag.
            let _ = self.set_freeze();
            let _ = sink.append_receipt(
                vec![
                    (
                        "event".to_string(),
                        Value::string("postcondition_failed_incident"),
                    ),
                    ("permit_id".to_string(), Value::string(permit_id)),
                    (
                        "request_digest".to_string(),
                        Value::string(&permit.request_digest),
                    ),
                ],
                now,
            );
        }
        ExecOutcome::Executed {
            postcondition_passed: post_ok,
            receipt_id,
        }
    }

    fn mark_consumed(
        &self,
        record: &mut Value,
        permit: &Permit,
        _outcome: &str,
    ) -> Result<(), String> {
        let mut consumed_permit = permit.clone();
        consumed_permit.consumed = true;
        if let Value::Obj(pairs) = record {
            for (k, v) in pairs.iter_mut() {
                if k == "permit" {
                    *v = consumed_permit.to_value();
                }
            }
        }
        self.save_permit_record(&permit.permit_id, record)
    }

    fn set_freeze(&self) -> Result<(), String> {
        fs::create_dir_all(&self.config.state_dir)
            .map_err(|e| format!("cannot create state dir: {}", e))?;
        fs::write(
            self.freeze_path(),
            "set by preservation-gate after a postcondition failure\n",
        )
        .map_err(|e| format!("cannot set freeze flag: {}", e))
    }
}

fn parse_entries(v: Option<&Value>) -> Vec<InventoryEntry> {
    match v {
        Some(Value::Arr(items)) => items
            .iter()
            .filter_map(|item| {
                Some(InventoryEntry {
                    path: item.get("path")?.as_str()?.to_string(),
                    sha256: item.get("sha256")?.as_str()?.to_string(),
                    bytes: item.get("bytes")?.as_u64()?,
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Build-output path class for regenerability (§3.2/§5: classification
/// is a deterministic predicate over path class + rebuild receipt,
/// never a model judgement). A path is in the build-output class if
/// any component is exactly `target` (the Rust build-output tree).
fn is_build_output_path(path: &str) -> bool {
    PathBuf::from(path)
        .components()
        .any(|c| c.as_os_str() == "target")
}

/// The postcondition predicates (§3.5 catalogue), as a pure function
/// over gate-taken pre/post state so they are unit-testable directly.
pub fn evaluate_postcondition(
    spec: &PostconditionSpec,
    pre_targets: &[InventoryEntry],
    pre_scope: &[InventoryEntry],
    post_scope: &[InventoryEntry],
    scope_watched: bool,
    targets_absent: bool,
    freed_bytes: u64,
) -> bool {
    if !targets_absent {
        return false;
    }
    match spec.predicate {
        PredicateId::FreeSpaceBound => {
            let min = spec.min_freed_bytes.unwrap_or(0);
            let max = spec.max_freed_bytes.unwrap_or(u64::MAX);
            freed_bytes >= min && freed_bytes <= max
        }
        PredicateId::TreeDelta | PredicateId::SiblingDigestStable => {
            if !scope_watched {
                return false;
            }
            // Expected post-scope = pre-scope minus the target objects,
            // byte for byte. Any other difference (sibling changed,
            // sibling vanished, new object appeared) fails.
            let target_keys: Vec<(String, String, u64)> = pre_targets
                .iter()
                .map(|e| (e.path.clone(), e.sha256.clone(), e.bytes))
                .collect();
            let mut expected: Vec<(String, String, u64)> = pre_scope
                .iter()
                .map(|e| (e.path.clone(), e.sha256.clone(), e.bytes))
                .filter(|k| !target_keys.contains(k))
                .collect();
            let mut actual: Vec<(String, String, u64)> = post_scope
                .iter()
                .map(|e| (e.path.clone(), e.sha256.clone(), e.bytes))
                .collect();
            expected.sort();
            actual.sort();
            expected == actual
        }
    }
}
