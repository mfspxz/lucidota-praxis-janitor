//! Gate-side inventory (§3.1) and copy index (§3.2).
//!
//! The gate never trusts a caller-supplied inventory: it walks the
//! filesystem itself, hashing every object it finds. The same walker
//! builds the copy index (digest -> locations) used to prove an object
//! is duplicated, and re-hashes preservation destinations for read-back
//! verification (the verifier role of §3.2/§5: the read is performed by
//! the gate process, a different party from whoever copied the bytes).

use crate::json::Value;
use crate::sha2::{hex_encode, sha256_hex, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One inventoried object: a single regular file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

impl InventoryEntry {
    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("bytes".to_string(), Value::u64(self.bytes)),
            ("path".to_string(), Value::string(&self.path)),
            ("sha256".to_string(), Value::string(&self.sha256)),
        ])
    }
}

/// Hash one file by streaming it (never loads a whole object into memory).
pub fn hash_file(path: &Path) -> Result<(String, u64), String> {
    let mut f = fs::File::open(path)
        .map_err(|e| format!("cannot open {}: {}", path.display(), e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total: u64 = 0;
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex_encode(&hasher.finalize()), total))
}

/// Walk a target path (file or directory, recursively) and return the
/// sorted inventory of regular files beneath it. Symlinks are refused:
/// a destructive operation must name what it actually removes, and a
/// symlink's target is a different object (fail-closed, §3.1 refusal
/// trigger: inventory cannot be completed exactly).
pub fn walk_inventory(root: &Path) -> Result<Vec<InventoryEntry>, String> {
    let mut out = Vec::new();
    walk_into(root, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk_into(path: &Path, out: &mut Vec<InventoryEntry>) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("cannot stat {}: {}", path.display(), e))?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        return Err(format!(
            "symlink in target set (refusing to inventory through it): {}",
            path.display()
        ));
    }
    if ft.is_file() {
        let (sha256, bytes) = hash_file(path)?;
        out.push(InventoryEntry {
            path: path.to_string_lossy().to_string(),
            sha256,
            bytes,
        });
        return Ok(());
    }
    if ft.is_dir() {
        let mut names: Vec<PathBuf> = Vec::new();
        let rd = fs::read_dir(path)
            .map_err(|e| format!("cannot list {}: {}", path.display(), e))?;
        for entry in rd {
            let entry = entry.map_err(|e| format!("cannot list {}: {}", path.display(), e))?;
            names.push(entry.path());
        }
        names.sort();
        for child in names {
            walk_into(&child, out)?;
        }
        return Ok(());
    }
    Err(format!(
        "special file in target set (not a regular file or directory): {}",
        path.display()
    ))
}

/// Digest of an inventory: sha256 over the canonical JSON of the sorted
/// entry list. This is the target-set digest when the inventory covers
/// exactly the target set.
pub fn inventory_digest(entries: &[InventoryEntry]) -> String {
    let arr = Value::Arr(entries.iter().map(|e| e.to_value()).collect());
    sha256_hex(arr.to_canonical().as_bytes())
}

/// Copy index (§3.2): digest -> set of locations where the gate itself
/// read and hashed that content. Built by walking index roots.
#[derive(Debug, Default)]
pub struct CopyIndex {
    pub locations: BTreeMap<String, Vec<String>>,
}

impl CopyIndex {
    pub fn build(roots: &[PathBuf]) -> Result<CopyIndex, String> {
        let mut index = CopyIndex::default();
        for root in roots {
            if !root.exists() {
                continue;
            }
            let entries = walk_inventory(root)?;
            for entry in entries {
                index
                    .locations
                    .entry(entry.sha256)
                    .or_default()
                    .push(entry.path);
            }
        }
        Ok(index)
    }

    /// Locations of a digest, excluding anything inside the blast radius
    /// (the target set itself: a copy inside what is being destroyed is
    /// not a copy).
    pub fn locations_outside<'a>(
        &'a self,
        digest: &str,
        blast_radius: &[String],
    ) -> Vec<&'a str> {
        match self.locations.get(digest) {
            None => Vec::new(),
            Some(paths) => paths
                .iter()
                .map(|p| p.as_str())
                .filter(|p| !blast_radius.iter().any(|t| is_within(p, t)))
                .collect(),
        }
    }
}

/// True if `path` equals `ancestor` or lies beneath it (path-component
/// comparison, not string prefix: /a/b2 is not within /a/b).
pub fn is_within(path: &str, ancestor: &str) -> bool {
    let p = Path::new(path);
    let a = Path::new(ancestor);
    p == a || p.starts_with(a)
}

/// Destination identity (§3.3): sha256 hex of the destination's
/// canonical (absolute, symlink-resolved) path string.
pub fn destination_id_for(path: &Path) -> Result<String, String> {
    let canon = fs::canonicalize(path)
        .map_err(|e| format!("cannot resolve destination {}: {}", path.display(), e))?;
    Ok(sha256_hex(canon.to_string_lossy().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_is_component_wise() {
        assert!(is_within("/a/b/c.txt", "/a/b"));
        assert!(is_within("/a/b", "/a/b"));
        assert!(!is_within("/a/b2/c.txt", "/a/b"));
        assert!(!is_within("/a", "/a/b"));
    }
}
