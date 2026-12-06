//! Request / permit data model, mirroring PRESERVATION-INVARIANT.md §2.
//!
//! Every type serializes to the canonical JSON form (crate::json); digests
//! are SHA-256 over canonical bytes. The request's target list is a *claim*:
//! the gate re-derives the affected set itself and refuses on any
//! difference (invariant §2, §3.1).

use crate::json::Value;
use crate::sha2::sha256_hex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Unlink,
    TrashEmpty,
    GitClean,
    GitResetHard,
    DriveDelete,
    DriveOverwrite,
    DbDrop,
    Evict,
    Migrate,
}

impl Operation {
    pub fn as_str(&self) -> &'static str {
        match self {
            Operation::Unlink => "Unlink",
            Operation::TrashEmpty => "TrashEmpty",
            Operation::GitClean => "GitClean",
            Operation::GitResetHard => "GitResetHard",
            Operation::DriveDelete => "DriveDelete",
            Operation::DriveOverwrite => "DriveOverwrite",
            Operation::DbDrop => "DbDrop",
            Operation::Evict => "Evict",
            Operation::Migrate => "Migrate",
        }
    }

    pub fn from_str(s: &str) -> Option<Operation> {
        Some(match s {
            "Unlink" => Operation::Unlink,
            "TrashEmpty" => Operation::TrashEmpty,
            "GitClean" => Operation::GitClean,
            "GitResetHard" => Operation::GitResetHard,
            "DriveDelete" => Operation::DriveDelete,
            "DriveOverwrite" => Operation::DriveOverwrite,
            "DbDrop" => Operation::DbDrop,
            "Evict" => Operation::Evict,
            "Migrate" => Operation::Migrate,
            _ => return None,
        })
    }

    /// Local path-removal operations: the only classes the postcondition
    /// catalogue (§3.5) covers in this implementation, and the only ones
    /// the gate will execute itself.
    pub fn is_local_removal(&self) -> bool {
        matches!(
            self,
            Operation::Unlink | Operation::TrashEmpty | Operation::Evict
        )
    }
}

/// One claimed target object (a single file; directories are expanded by
/// the gate's own inventory pass, never trusted from the caller).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetClaim {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// The scope an authority grant covers — exactly, per §3.4: operation
/// class, target-set digest, expiry, use count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub operation: Operation,
    pub target_set_digest: String,
    pub expiry_unix: i64,
    pub use_count: u32,
}

impl Scope {
    /// Canonical bytes that the grantor signs (wsig1 over these bytes).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        self.to_value().to_canonical().into_bytes()
    }

    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("expiry_unix".to_string(), Value::i64(self.expiry_unix)),
            ("operation".to_string(), Value::string(self.operation.as_str())),
            (
                "target_set_digest".to_string(),
                Value::string(&self.target_set_digest),
            ),
            ("use_count".to_string(), Value::u64(self.use_count as u64)),
            ("v".to_string(), Value::i64(1)),
        ])
    }

    pub fn from_value(v: &Value) -> Result<Scope, String> {
        Ok(Scope {
            operation: Operation::from_str(
                v.get("operation")
                    .and_then(|x| x.as_str())
                    .ok_or("scope.operation missing")?,
            )
            .ok_or("scope.operation unknown")?,
            target_set_digest: v
                .get("target_set_digest")
                .and_then(|x| x.as_str())
                .ok_or("scope.target_set_digest missing")?
                .to_string(),
            expiry_unix: v
                .get("expiry_unix")
                .and_then(|x| x.as_i64())
                .ok_or("scope.expiry_unix missing")?,
            use_count: v
                .get("use_count")
                .and_then(|x| x.as_u64())
                .ok_or("scope.use_count missing")? as u32,
        })
    }
}

/// Authority presented with a request (§3.4). Exactly three shapes:
/// a scoped signed grant, a signed class policy, or prose. Prose is
/// represented so the gate can refuse it by name — a brief, a memory
/// file, or a chat order quoted as text is never machine authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Authority {
    Scoped {
        grantor_key_id: String,
        scope: Scope,
        /// wsig1 signature over scope.canonical_bytes()
        signature: String,
    },
    ClassPolicy {
        policy_id: String,
        grantor_key_id: String,
        operation: Operation,
        path_class_prefix: String,
        requires_regenerable: bool,
        expiry_unix: i64,
        /// wsig1 signature over the policy's canonical bytes (sans signature)
        signature: String,
    },
    Prose {
        claim: String,
    },
}

impl Authority {
    /// Canonical bytes a class policy's grantor signs.
    pub fn class_policy_canonical_bytes(
        policy_id: &str,
        grantor_key_id: &str,
        operation: Operation,
        path_class_prefix: &str,
        requires_regenerable: bool,
        expiry_unix: i64,
    ) -> Vec<u8> {
        Value::obj(vec![
            ("expiry_unix".to_string(), Value::i64(expiry_unix)),
            ("grantor_key_id".to_string(), Value::string(grantor_key_id)),
            ("operation".to_string(), Value::string(operation.as_str())),
            (
                "path_class_prefix".to_string(),
                Value::string(path_class_prefix),
            ),
            ("policy_id".to_string(), Value::string(policy_id)),
            (
                "requires_regenerable".to_string(),
                Value::Bool(requires_regenerable),
            ),
            ("v".to_string(), Value::i64(1)),
        ])
        .to_canonical()
        .into_bytes()
    }

    pub fn to_value(&self) -> Value {
        match self {
            Authority::Scoped {
                grantor_key_id,
                scope,
                signature,
            } => Value::obj(vec![
                ("grantor_key_id".to_string(), Value::string(grantor_key_id)),
                ("kind".to_string(), Value::string("scoped")),
                ("scope".to_string(), scope.to_value()),
                ("signature".to_string(), Value::string(signature)),
            ]),
            Authority::ClassPolicy {
                policy_id,
                grantor_key_id,
                operation,
                path_class_prefix,
                requires_regenerable,
                expiry_unix,
                signature,
            } => Value::obj(vec![
                ("expiry_unix".to_string(), Value::i64(*expiry_unix)),
                ("grantor_key_id".to_string(), Value::string(grantor_key_id)),
                ("kind".to_string(), Value::string("class_policy")),
                ("operation".to_string(), Value::string(operation.as_str())),
                (
                    "path_class_prefix".to_string(),
                    Value::string(path_class_prefix),
                ),
                ("policy_id".to_string(), Value::string(policy_id)),
                (
                    "requires_regenerable".to_string(),
                    Value::Bool(*requires_regenerable),
                ),
                ("signature".to_string(), Value::string(signature)),
            ]),
            Authority::Prose { claim } => Value::obj(vec![
                ("claim".to_string(), Value::string(claim)),
                ("kind".to_string(), Value::string("prose")),
            ]),
        }
    }

    pub fn from_value(v: &Value) -> Result<Authority, String> {
        let kind = v
            .get("kind")
            .and_then(|x| x.as_str())
            .ok_or("authority.kind missing")?;
        match kind {
            "scoped" => Ok(Authority::Scoped {
                grantor_key_id: v
                    .get("grantor_key_id")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.grantor_key_id missing")?
                    .to_string(),
                scope: Scope::from_value(v.get("scope").ok_or("authority.scope missing")?)?,
                signature: v
                    .get("signature")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.signature missing")?
                    .to_string(),
            }),
            "class_policy" => Ok(Authority::ClassPolicy {
                policy_id: v
                    .get("policy_id")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.policy_id missing")?
                    .to_string(),
                grantor_key_id: v
                    .get("grantor_key_id")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.grantor_key_id missing")?
                    .to_string(),
                operation: Operation::from_str(
                    v.get("operation")
                        .and_then(|x| x.as_str())
                        .ok_or("authority.operation missing")?,
                )
                .ok_or("authority.operation unknown")?,
                path_class_prefix: v
                    .get("path_class_prefix")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.path_class_prefix missing")?
                    .to_string(),
                requires_regenerable: v
                    .get("requires_regenerable")
                    .and_then(|x| x.as_bool())
                    .ok_or("authority.requires_regenerable missing")?,
                expiry_unix: v
                    .get("expiry_unix")
                    .and_then(|x| x.as_i64())
                    .ok_or("authority.expiry_unix missing")?,
                signature: v
                    .get("signature")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.signature missing")?
                    .to_string(),
            }),
            "prose" => Ok(Authority::Prose {
                claim: v
                    .get("claim")
                    .and_then(|x| x.as_str())
                    .ok_or("authority.claim missing")?
                    .to_string(),
            }),
            other => Err(format!("authority.kind unknown: {}", other)),
        }
    }

    /// Digest of the authority as presented (signature included): binds
    /// the permit to this exact authority object.
    pub fn digest(&self) -> String {
        sha256_hex(self.to_value().to_canonical().as_bytes())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestClass {
    Archive,
    Staging,
}

impl DestClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            DestClass::Archive => "archive",
            DestClass::Staging => "staging",
        }
    }
    pub fn from_str(s: &str) -> Option<DestClass> {
        match s {
            "archive" => Some(DestClass::Archive),
            "staging" => Some(DestClass::Staging),
            _ => None,
        }
    }
}

/// A claimed preservation copy for one object (§3.2). The claim names a
/// destination; the gate proves the copy by reading the destination
/// itself — the claim alone is never evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationProof {
    pub object_sha256: String,
    /// Gate-resolvable destination identity: sha256 hex of the
    /// destination's canonical path (local destinations in this
    /// implementation; Drive/remote ids are UNKNOWN to the local gate
    /// and therefore refuse — §3.3, status UNKNOWN counts as missing).
    pub destination_id: String,
    pub destination_path: String,
    pub destination_class: DestClass,
}

/// A signed rebuild receipt: the only acceptable evidence that an object
/// is regenerable (§3.2). An unsigned claim of regenerability — the
/// cargo-registry failure shape — is not evidence and refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildReceipt {
    pub object_sha256: String,
    pub builder: String,
    pub ts_unix: i64,
    pub signer_key_id: String,
    /// wsig1 signature over canonical receipt bytes (sans signature)
    pub signature: String,
}

impl RebuildReceipt {
    pub fn canonical_bytes(
        object_sha256: &str,
        builder: &str,
        ts_unix: i64,
        signer_key_id: &str,
    ) -> Vec<u8> {
        Value::obj(vec![
            ("builder".to_string(), Value::string(builder)),
            ("object_sha256".to_string(), Value::string(object_sha256)),
            ("signer_key_id".to_string(), Value::string(signer_key_id)),
            ("ts_unix".to_string(), Value::i64(ts_unix)),
            ("v".to_string(), Value::i64(1)),
        ])
        .to_canonical()
        .into_bytes()
    }

    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("builder".to_string(), Value::string(&self.builder)),
            ("object_sha256".to_string(), Value::string(&self.object_sha256)),
            ("signature".to_string(), Value::string(&self.signature)),
            ("signer_key_id".to_string(), Value::string(&self.signer_key_id)),
            ("ts_unix".to_string(), Value::i64(self.ts_unix)),
        ])
    }

    pub fn from_value(v: &Value) -> Result<RebuildReceipt, String> {
        Ok(RebuildReceipt {
            object_sha256: v
                .get("object_sha256")
                .and_then(|x| x.as_str())
                .ok_or("receipt.object_sha256 missing")?
                .to_string(),
            builder: v
                .get("builder")
                .and_then(|x| x.as_str())
                .ok_or("receipt.builder missing")?
                .to_string(),
            ts_unix: v
                .get("ts_unix")
                .and_then(|x| x.as_i64())
                .ok_or("receipt.ts_unix missing")?,
            signer_key_id: v
                .get("signer_key_id")
                .and_then(|x| x.as_str())
                .ok_or("receipt.signer_key_id missing")?
                .to_string(),
            signature: v
                .get("signature")
                .and_then(|x| x.as_str())
                .ok_or("receipt.signature missing")?
                .to_string(),
        })
    }
}

/// Per-object regenerability claim. `receipt: None` is the unprobed
/// claim — present in the model so the gate can refuse it by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegenerableClaim {
    pub object_sha256: String,
    pub receipt: Option<RebuildReceipt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredicateId {
    TreeDelta,
    FreeSpaceBound,
    SiblingDigestStable,
}

impl PredicateId {
    pub fn as_str(&self) -> &'static str {
        match self {
            PredicateId::TreeDelta => "TreeDelta",
            PredicateId::FreeSpaceBound => "FreeSpaceBound",
            PredicateId::SiblingDigestStable => "SiblingDigestStable",
        }
    }
    pub fn from_str(s: &str) -> Option<PredicateId> {
        match s {
            "TreeDelta" => Some(PredicateId::TreeDelta),
            "FreeSpaceBound" => Some(PredicateId::FreeSpaceBound),
            "SiblingDigestStable" => Some(PredicateId::SiblingDigestStable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostconditionSpec {
    pub predicate: PredicateId,
    pub min_freed_bytes: Option<u64>,
    pub max_freed_bytes: Option<u64>,
}

/// The DestructionRequest (§2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestructionRequest {
    pub requester: String,
    pub lease_id: String,
    pub operation: Operation,
    pub targets: Vec<TargetClaim>,
    pub authority: Authority,
    pub preservation: Vec<PreservationProof>,
    pub regenerable: Vec<RegenerableClaim>,
    pub postcondition: PostconditionSpec,
}

impl DestructionRequest {
    pub fn to_value(&self) -> Value {
        let targets = Value::Arr(
            self.targets
                .iter()
                .map(|t| {
                    Value::obj(vec![
                        ("bytes".to_string(), Value::u64(t.bytes)),
                        ("path".to_string(), Value::string(&t.path)),
                        ("sha256".to_string(), Value::string(&t.sha256)),
                    ])
                })
                .collect(),
        );
        let preservation = Value::Arr(
            self.preservation
                .iter()
                .map(|p| {
                    Value::obj(vec![
                        (
                            "destination_class".to_string(),
                            Value::string(p.destination_class.as_str()),
                        ),
                        (
                            "destination_id".to_string(),
                            Value::string(&p.destination_id),
                        ),
                        (
                            "destination_path".to_string(),
                            Value::string(&p.destination_path),
                        ),
                        ("object_sha256".to_string(), Value::string(&p.object_sha256)),
                    ])
                })
                .collect(),
        );
        let regenerable = Value::Arr(
            self.regenerable
                .iter()
                .map(|r| {
                    let mut pairs = vec![(
                        "object_sha256".to_string(),
                        Value::string(&r.object_sha256),
                    )];
                    if let Some(receipt) = &r.receipt {
                        pairs.push(("receipt".to_string(), receipt.to_value()));
                    }
                    Value::obj(pairs)
                })
                .collect(),
        );
        let mut post = vec![(
            "predicate".to_string(),
            Value::string(self.postcondition.predicate.as_str()),
        )];
        if let Some(min) = self.postcondition.min_freed_bytes {
            post.push(("min_freed_bytes".to_string(), Value::u64(min)));
        }
        if let Some(max) = self.postcondition.max_freed_bytes {
            post.push(("max_freed_bytes".to_string(), Value::u64(max)));
        }
        Value::obj(vec![
            ("authority".to_string(), self.authority.to_value()),
            ("lease_id".to_string(), Value::string(&self.lease_id)),
            ("operation".to_string(), Value::string(self.operation.as_str())),
            ("postcondition".to_string(), Value::obj(post)),
            ("preservation".to_string(), preservation),
            ("regenerable".to_string(), regenerable),
            ("requester".to_string(), Value::string(&self.requester)),
            ("targets".to_string(), targets),
            ("v".to_string(), Value::i64(1)),
        ])
    }

    pub fn from_value(v: &Value) -> Result<DestructionRequest, String> {
        let targets = v
            .get("targets")
            .and_then(|x| x.as_arr())
            .ok_or("targets missing")?
            .iter()
            .map(|t| {
                Ok(TargetClaim {
                    path: t
                        .get("path")
                        .and_then(|x| x.as_str())
                        .ok_or("target.path missing")?
                        .to_string(),
                    sha256: t
                        .get("sha256")
                        .and_then(|x| x.as_str())
                        .ok_or("target.sha256 missing")?
                        .to_string(),
                    bytes: t
                        .get("bytes")
                        .and_then(|x| x.as_u64())
                        .ok_or("target.bytes missing")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let preservation = match v.get("preservation") {
            Some(Value::Arr(items)) => items
                .iter()
                .map(|p| {
                    Ok(PreservationProof {
                        object_sha256: p
                            .get("object_sha256")
                            .and_then(|x| x.as_str())
                            .ok_or("proof.object_sha256 missing")?
                            .to_string(),
                        destination_id: p
                            .get("destination_id")
                            .and_then(|x| x.as_str())
                            .ok_or("proof.destination_id missing")?
                            .to_string(),
                        destination_path: p
                            .get("destination_path")
                            .and_then(|x| x.as_str())
                            .ok_or("proof.destination_path missing")?
                            .to_string(),
                        destination_class: DestClass::from_str(
                            p.get("destination_class")
                                .and_then(|x| x.as_str())
                                .ok_or("proof.destination_class missing")?,
                        )
                        .ok_or("proof.destination_class unknown")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            _ => Vec::new(),
        };
        let regenerable = match v.get("regenerable") {
            Some(Value::Arr(items)) => items
                .iter()
                .map(|r| {
                    let receipt = match r.get("receipt") {
                        Some(rv) => Some(RebuildReceipt::from_value(rv)?),
                        None => None,
                    };
                    Ok(RegenerableClaim {
                        object_sha256: r
                            .get("object_sha256")
                            .and_then(|x| x.as_str())
                            .ok_or("regenerable.object_sha256 missing")?
                            .to_string(),
                        receipt,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            _ => Vec::new(),
        };
        let post = v.get("postcondition").ok_or("postcondition missing")?;
        Ok(DestructionRequest {
            requester: v
                .get("requester")
                .and_then(|x| x.as_str())
                .ok_or("requester missing")?
                .to_string(),
            lease_id: v
                .get("lease_id")
                .and_then(|x| x.as_str())
                .ok_or("lease_id missing")?
                .to_string(),
            operation: Operation::from_str(
                v.get("operation")
                    .and_then(|x| x.as_str())
                    .ok_or("operation missing")?,
            )
            .ok_or("operation unknown")?,
            targets,
            authority: Authority::from_value(
                v.get("authority").ok_or("authority missing")?,
            )?,
            preservation,
            regenerable,
            postcondition: PostconditionSpec {
                predicate: PredicateId::from_str(
                    post.get("predicate")
                        .and_then(|x| x.as_str())
                        .ok_or("postcondition.predicate missing")?,
                )
                .ok_or("postcondition.predicate unknown")?,
                min_freed_bytes: post.get("min_freed_bytes").and_then(|x| x.as_u64()),
                max_freed_bytes: post.get("max_freed_bytes").and_then(|x| x.as_u64()),
            },
        })
    }

    /// sha256 of the canonical request — the idempotency key (§2):
    /// replaying the same request yields the same digest and verdict.
    pub fn digest(&self) -> String {
        sha256_hex(self.to_value().to_canonical().as_bytes())
    }
}

/// A single-use permit, bound to (request digest, target-set digest,
/// authority digest) and to the requester's lease (ref-lease-queue
/// pattern: lease id + TTL + single-use flag). Expires in minutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    pub permit_id: String,
    pub request_digest: String,
    pub target_set_digest: String,
    pub authority_digest: String,
    pub requester: String,
    pub lease_id: String,
    pub operation: Operation,
    pub issued_unix: i64,
    pub expiry_unix: i64,
    pub consumed: bool,
}

impl Permit {
    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("authority_digest".to_string(), Value::string(&self.authority_digest)),
            ("consumed".to_string(), Value::Bool(self.consumed)),
            ("expiry_unix".to_string(), Value::i64(self.expiry_unix)),
            ("issued_unix".to_string(), Value::i64(self.issued_unix)),
            ("lease_id".to_string(), Value::string(&self.lease_id)),
            ("operation".to_string(), Value::string(self.operation.as_str())),
            ("permit_id".to_string(), Value::string(&self.permit_id)),
            ("request_digest".to_string(), Value::string(&self.request_digest)),
            ("requester".to_string(), Value::string(&self.requester)),
            (
                "target_set_digest".to_string(),
                Value::string(&self.target_set_digest),
            ),
            ("v".to_string(), Value::i64(1)),
        ])
    }

    pub fn from_value(v: &Value) -> Result<Permit, String> {
        Ok(Permit {
            permit_id: v
                .get("permit_id")
                .and_then(|x| x.as_str())
                .ok_or("permit.permit_id missing")?
                .to_string(),
            request_digest: v
                .get("request_digest")
                .and_then(|x| x.as_str())
                .ok_or("permit.request_digest missing")?
                .to_string(),
            target_set_digest: v
                .get("target_set_digest")
                .and_then(|x| x.as_str())
                .ok_or("permit.target_set_digest missing")?
                .to_string(),
            authority_digest: v
                .get("authority_digest")
                .and_then(|x| x.as_str())
                .ok_or("permit.authority_digest missing")?
                .to_string(),
            requester: v
                .get("requester")
                .and_then(|x| x.as_str())
                .ok_or("permit.requester missing")?
                .to_string(),
            lease_id: v
                .get("lease_id")
                .and_then(|x| x.as_str())
                .ok_or("permit.lease_id missing")?
                .to_string(),
            operation: Operation::from_str(
                v.get("operation")
                    .and_then(|x| x.as_str())
                    .ok_or("permit.operation missing")?,
            )
            .ok_or("permit.operation unknown")?,
            issued_unix: v
                .get("issued_unix")
                .and_then(|x| x.as_i64())
                .ok_or("permit.issued_unix missing")?,
            expiry_unix: v
                .get("expiry_unix")
                .and_then(|x| x.as_i64())
                .ok_or("permit.expiry_unix missing")?,
            consumed: v
                .get("consumed")
                .and_then(|x| x.as_bool())
                .ok_or("permit.consumed missing")?,
        })
    }
}
