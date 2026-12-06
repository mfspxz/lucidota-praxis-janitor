//! Proof Ledger interface (§3.6).
//!
//! Two operations, deliberately separated:
//! - `probe_liveness` is READ-ONLY against the ledger directory: it
//!   finds the active ledger file, reads its tail, and establishes that
//!   the last record parses and is fresh within the policy bound. A
//!   silent ledger refuses everything — this converts the 45.5-hour
//!   ledger gap of 2026-11-29..12-01 (INCIDENT-RECONSTRUCTION §7) from
//!   a silent governance failure into a hard stop.
//! - `append_receipt` is the gate's own write path for gate receipts,
//!   following the estate's guarded-append pattern (single write under
//!   an exclusive lock file, then read-back verification) and the
//!   ledger record shape {type, ts, actor, ..., id, seq} that
//!   ~/ledger/ledger.py's append_locked produces. A receipt never
//!   establishes its own correctness: its claims point at digests any
//!   third party can recompute (invariant §3.6).

use crate::json::{self, Value};
use crate::sha2::sha256_hex;
use crate::timeutil;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivenessReport {
    pub alive: bool,
    pub ledger_file: String,
    pub last_seq: Option<u64>,
    pub last_ts_unix: Option<i64>,
    pub age_secs: Option<i64>,
    pub reason: String,
}

/// Find the active (highest-numbered) ledger-NNNN.jsonl in a directory.
pub fn active_ledger_file(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut best: Option<(u32, PathBuf)> = None;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(rest) = name.strip_prefix("ledger-") {
            if let Some(num) = rest.strip_suffix(".jsonl") {
                if let Ok(n) = num.parse::<u32>() {
                    if best.as_ref().map(|(b, _)| n > *b).unwrap_or(true) {
                        best = Some((n, entry.path()));
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Read the last complete record of a ledger file. Returns the raw line
/// and its parsed value. A torn (unterminated, unparseable) tail is an
/// error, not a record — mirroring ledger.py's torn-line doctrine.
fn read_last_record(path: &Path) -> Result<(String, Value), String> {
    let mut f = fs::File::open(path)
        .map_err(|e| format!("cannot open ledger {}: {}", path.display(), e))?;
    let size = f
        .metadata()
        .map_err(|e| format!("cannot stat ledger {}: {}", path.display(), e))?
        .len();
    if size == 0 {
        return Err(format!("ledger {} is empty", path.display()));
    }
    let window = std::cmp::min(size, 1 << 20);
    f.seek(SeekFrom::Start(size - window))
        .map_err(|e| format!("cannot seek ledger: {}", e))?;
    let mut buf = Vec::with_capacity(window as usize);
    f.read_to_end(&mut buf)
        .map_err(|e| format!("cannot read ledger: {}", e))?;
    let text = String::from_utf8_lossy(&buf);
    let trimmed = text.trim_end_matches('\n').trim_end_matches('\r');
    let last_line = trimmed
        .rsplit('\n')
        .next()
        .ok_or("ledger has no records")?
        .trim()
        .to_string();
    if last_line.is_empty() {
        return Err("ledger tail is blank".to_string());
    }
    let value = json::parse(&last_line)
        .map_err(|e| format!("ledger tail record does not parse (torn tail?): {}", e))?;
    Ok((last_line, value))
}

/// Read-only liveness probe. `max_age_secs` is the policy bound on the
/// age of the last append; `now_unix` is injectable for tests.
pub fn probe_liveness(dir: &Path, max_age_secs: i64, now_unix: i64) -> LivenessReport {
    let fail = |file: &str, reason: String| LivenessReport {
        alive: false,
        ledger_file: file.to_string(),
        last_seq: None,
        last_ts_unix: None,
        age_secs: None,
        reason,
    };
    let file = match active_ledger_file(dir) {
        Some(f) => f,
        None => {
            return fail(
                "",
                format!("no ledger-NNNN.jsonl found in {}", dir.display()),
            )
        }
    };
    let file_name = file.to_string_lossy().to_string();
    let (_, record) = match read_last_record(&file) {
        Ok(r) => r,
        Err(e) => return fail(&file_name, e),
    };
    let ts_str = match record.get("ts").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return fail(&file_name, "last ledger record has no ts".to_string()),
    };
    let ts = match timeutil::iso_to_unix(&ts_str) {
        Some(t) => t,
        None => {
            return fail(
                &file_name,
                format!("last ledger record ts unparseable: {}", ts_str),
            )
        }
    };
    let seq = record.get("seq").and_then(|v| v.as_u64());
    let age = now_unix - ts;
    if age < -300 {
        return LivenessReport {
            alive: false,
            ledger_file: file_name,
            last_seq: seq,
            last_ts_unix: Some(ts),
            age_secs: Some(age),
            reason: format!("last ledger record is {}s in the future", -age),
        };
    }
    if age > max_age_secs {
        return LivenessReport {
            alive: false,
            ledger_file: file_name,
            last_seq: seq,
            last_ts_unix: Some(ts),
            age_secs: Some(age),
            reason: format!(
                "ledger silent for {}s (policy bound {}s) — refusing all destructive operations",
                age, max_age_secs
            ),
        };
    }
    LivenessReport {
        alive: true,
        ledger_file: file_name,
        last_seq: seq,
        last_ts_unix: Some(ts),
        age_secs: Some(age),
        reason: format!("ledger alive: last append {}s ago", age),
    }
}

/// Search the active ledger for a restore-exercise record naming a
/// destination (§3.3 corroboration: the receipt is a ledger record
/// written by the exercise runner, a third party). Returns the record's
/// timestamp if a matching, parseable record exists.
pub fn find_restore_exercise(dir: &Path, destination_id: &str) -> Option<i64> {
    let file = active_ledger_file(dir)?;
    let text = fs::read_to_string(&file).ok()?;
    let mut found: Option<i64> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || !line.contains("restore_exercise") {
            continue;
        }
        if let Ok(v) = json::parse(line) {
            if v.get("type").and_then(|t| t.as_str()) == Some("restore_exercise")
                && v.get("destination_id").and_then(|d| d.as_str()) == Some(destination_id)
            {
                if let Some(ts) = v
                    .get("ts")
                    .and_then(|t| t.as_str())
                    .and_then(timeutil::iso_to_unix)
                {
                    found = Some(ts);
                }
            }
        }
    }
    found
}

/// The gate's receipt sink. Appends are single-line writes under an
/// exclusive lock file, followed by read-back verification of the exact
/// record (the wsign guarded_append pattern). Refuses to append onto a
/// torn tail: a ledger whose last line does not parse is treated as
/// not writable by the gate (fail-closed, §3.6 refusal trigger).
pub struct LedgerSink {
    pub dir: PathBuf,
}

impl LedgerSink {
    pub fn new(dir: PathBuf) -> LedgerSink {
        LedgerSink { dir }
    }

    /// Append one gate receipt record (fields supplied by the caller;
    /// `type`, `ts`, `actor`, `id`, `seq` are set here). Returns the
    /// record id on verified success.
    pub fn append_receipt(&self, fields: Vec<(String, Value)>, now_unix: i64) -> Result<String, String> {
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("cannot create ledger dir {}: {}", self.dir.display(), e))?;
        // Lock: exclusive create of a sibling lock file, bounded spin.
        let lock_path = self.dir.join("ledger-gate.lock");
        let mut lock_file = None;
        for _ in 0..200 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(f) => {
                    lock_file = Some(f);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(25)),
            }
        }
        let _lock = lock_file.ok_or("could not acquire ledger lock (held by another writer)")?;
        let result = self.append_locked(fields, now_unix);
        let _ = fs::remove_file(&lock_path);
        result
    }

    fn append_locked(&self, fields: Vec<(String, Value)>, now_unix: i64) -> Result<String, String> {
        let file = match active_ledger_file(&self.dir) {
            Some(f) => f,
            None => self.dir.join("ledger-0001.jsonl"),
        };
        // Establish seq and tail health.
        let (seq, tail_ok) = if file.exists() {
            let text = fs::read_to_string(&file)
                .map_err(|e| format!("cannot read ledger {}: {}", file.display(), e))?;
            let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let tail_ok = match lines.last() {
                Some(last) => json::parse(last).is_ok(),
                None => true,
            };
            (lines.len() as u64 + 1, tail_ok)
        } else {
            (1, true)
        };
        if !tail_ok {
            return Err(
                "ledger tail does not parse (torn record) — gate will not append".to_string(),
            );
        }
        let mut record = vec![
            ("actor".to_string(), Value::string("preservation-gate")),
            ("ts".to_string(), Value::string(&timeutil::unix_to_iso(now_unix))),
            ("type".to_string(), Value::string("preservation_gate")),
        ];
        record.extend(fields);
        // id = sha256 of the canonical record without id/seq (the
        // ledger.py record shape: id is a content hash, seq is assigned
        // under the lock).
        let id = sha256_hex(Value::obj(record.clone()).to_canonical().as_bytes());
        record.push(("id".to_string(), Value::string(&id)));
        record.push(("seq".to_string(), Value::u64(seq)));
        let line = Value::obj(record).to_canonical();
        {
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .map_err(|e| format!("cannot open ledger for append: {}", e))?;
            // Heal-check: if the file does not end with a newline but the
            // tail parses, terminate it before our write (ledger.py's
            // lossless-repair rule) so records never glue together.
            let needs_nl = file
                .metadata()
                .map(|m| m.len() > 0)
                .unwrap_or(false)
                && !fs::read(&file)
                    .map(|b| b.ends_with(b"\n"))
                    .unwrap_or(true);
            if needs_nl {
                f.write_all(b"\n").map_err(|e| format!("ledger write failed: {}", e))?;
            }
            f.write_all(line.as_bytes())
                .and_then(|_| f.write_all(b"\n"))
                .and_then(|_| f.sync_all())
                .map_err(|e| format!("ledger append failed: {}", e))?;
        }
        // Read-back verification: the last record must be ours, intact.
        let (_, last) = read_last_record(&file)?;
        match last.get("id").and_then(|v| v.as_str()) {
            Some(written) if written == id => Ok(id),
            _ => Err("ledger read-back verification failed (record not intact)".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-fixtures")
            .join(format!("ledger-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn probe_detects_silent_ledger() {
        let dir = scratch("silent");
        // Last append 45.5 hours before `now` — the incident's gap shape.
        let now = 1_800_000_000i64;
        let stale = now - 45 * 3600 - 1800;
        let line = format!(
            "{{\"seq\":23162,\"ts\":\"{}\",\"type\":\"note\"}}",
            timeutil::unix_to_iso(stale)
        );
        fs::write(dir.join("ledger-0001.jsonl"), line + "\n").unwrap();
        let report = probe_liveness(&dir, 7200, now);
        assert!(!report.alive);
        assert!(report.reason.contains("silent"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_accepts_fresh_ledger_and_sink_roundtrips() {
        let dir = scratch("fresh");
        let now = 1_800_000_000i64;
        let line = format!(
            "{{\"seq\":1,\"ts\":\"{}\",\"type\":\"note\"}}",
            timeutil::unix_to_iso(now - 60)
        );
        fs::write(dir.join("ledger-0001.jsonl"), line + "\n").unwrap();
        let report = probe_liveness(&dir, 7200, now);
        assert!(report.alive, "{}", report.reason);
        assert_eq!(report.last_seq, Some(1));

        let sink = LedgerSink::new(dir.clone());
        let id = sink
            .append_receipt(
                vec![("event".to_string(), Value::string("refused"))],
                now,
            )
            .unwrap();
        assert_eq!(id.len(), 64);
        let report2 = probe_liveness(&dir, 7200, now);
        assert!(report2.alive);
        assert_eq!(report2.last_seq, Some(2));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_missing_ledger_is_dead() {
        let dir = scratch("missing");
        let report = probe_liveness(&dir, 7200, 1_800_000_000);
        assert!(!report.alive);
        let _ = fs::remove_dir_all(&dir);
    }
}
