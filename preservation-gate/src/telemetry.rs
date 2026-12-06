//! P1-schema cost/supervision telemetry for Rust production entry points
//! (Abolish Lane B, 2026-12-01).
//!
//! One append-only JSONL event per pgate invocation, schema-identical to
//! the Python emitter (abolish-bureaucracy/instrumentation/instrument.py):
//! same field names, same id derivations (sha256 of canonical JSON —
//! never a salted hash), tokens null when the caller cannot observe them.
//! This module is the first Rust emitter for the class "Rust production
//! entry points"; pgate is its first wired entry point.
//!
//! Best-effort by design: a telemetry failure prints a stderr note and
//! never changes the gate's verdict, output, or exit code. Preservation
//! enforcement outranks metering. Sink: $ABOLISH_EVENTS, else the estate
//! events log next to instrument.py.

use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use crate::json::Value;
use crate::sha2::sha256_hex;
use crate::timeutil::unix_to_iso;

const STAGE: &str = "main";

pub fn sink_path() -> PathBuf {
    if let Ok(p) = std::env::var("ABOLISH_EVENTS") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/hatch".to_string());
    PathBuf::from(home).join("workspace/abolish-bureaucracy/instrumentation/events.jsonl")
}

fn now_iso_us() -> String {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let base = unix_to_iso(d.as_secs() as i64);
    format!("{}.{:06}Z", base.trim_end_matches('Z'), d.subsec_micros())
}

fn cpu_seconds() -> Option<f64> {
    // Linux /proc/self/stat: utime is field 14, stime field 15, USER_HZ=100.
    // After the parenthesised comm, whitespace fields start at field 3
    // (state), so utime is index 11 and stime index 12 of the remainder.
    let text = std::fs::read_to_string("/proc/self/stat").ok()?;
    let after = text.rsplit(')').next()?;
    let f: Vec<&str> = after.split_whitespace().collect();
    let ut: f64 = f.get(11)?.parse().ok()?;
    let st: f64 = f.get(12)?.parse().ok()?;
    Some((ut + st) / 100.0)
}

fn num6(x: f64) -> Value {
    let mut s = format!("{:.6}", x);
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.push('0');
    }
    Value::Num(s)
}

struct Ctx {
    task_id: String,
    correlation_id: String,
    run_id: String,
    parent_span_id: Option<String>,
    ts_utc: String,
}

fn derive_ctx(entry_point: &str) -> Ctx {
    let ts_utc = now_iso_us();
    let pid = std::process::id();
    let task_id =
        std::env::var("ABOLISH_TASK_ID").unwrap_or_else(|_| "pgate-run".to_string());
    let ident = format!(
        "{{\"entry_point\":{},\"pid\":{},\"started_utc\":{},\"task_id\":{}}}",
        Value::string(entry_point).to_canonical(),
        pid,
        Value::string(&ts_utc).to_canonical(),
        Value::string(&task_id).to_canonical()
    );
    let run_id = sha256_hex(ident.as_bytes());
    let correlation_id = match std::env::var("ABOLISH_CORRELATION_ID") {
        Ok(c) if !c.is_empty() => c,
        _ => {
            let cident = format!(
                "{{\"entry_point\":{},\"kind\":\"correlation\",\"pid\":{},\"started_utc\":{},\"task_id\":{}}}",
                Value::string(entry_point).to_canonical(),
                pid,
                Value::string(&ts_utc).to_canonical(),
                Value::string(&task_id).to_canonical()
            );
            sha256_hex(cident.as_bytes())
        }
    };
    let parent_span_id = std::env::var("ABOLISH_PARENT_SPAN_ID")
        .ok()
        .filter(|s| !s.is_empty());
    Ctx {
        task_id,
        correlation_id,
        run_id,
        parent_span_id,
        ts_utc,
    }
}

fn event_line(
    entry_point: &str,
    subcommand: &str,
    exit_code: u8,
    wall_s: f64,
    cpu_s: Option<f64>,
    ctx: &Ctx,
) -> String {
    let span_src = format!(
        "{{\"correlation_id\":{},\"run_id\":{},\"seq\":1,\"stage\":{}}}",
        Value::string(&ctx.correlation_id).to_canonical(),
        Value::string(&ctx.run_id).to_canonical(),
        Value::string(STAGE).to_canonical()
    );
    let span_full = sha256_hex(span_src.as_bytes());
    let span_id = &span_full[..32];
    // Outcome convention (INSTRUMENTATION.md): the subject's result —
    // exit 0 = the invocation's work verified; non-zero = it failed its
    // gate or errored. exit_code is carried verbatim to disambiguate
    // (1 = gate verdict against the request, 2 = usage/IO error).
    let outcome = if exit_code == 0 { "verified" } else { "failed" };
    Value::obj(vec![
        ("api_calls".to_string(), Value::u64(0)),
        ("correlation_id".to_string(), Value::string(&ctx.correlation_id)),
        ("cost_amount".to_string(), Value::Null),
        ("cost_currency".to_string(), Value::Null),
        (
            "cpu_s".to_string(),
            cpu_s.map(num6).unwrap_or(Value::Null),
        ),
        ("entry_point".to_string(), Value::string(entry_point)),
        ("exit_code".to_string(), Value::u64(exit_code as u64)),
        (
            "human_intervention".to_string(),
            Value::obj(vec![
                ("kind".to_string(), Value::Null),
                ("occurred".to_string(), Value::Bool(false)),
            ]),
        ),
        ("kind".to_string(), Value::string("run")),
        ("outcome".to_string(), Value::string(outcome)),
        (
            "parent_span_id".to_string(),
            ctx.parent_span_id
                .as_deref()
                .map(Value::string)
                .unwrap_or(Value::Null),
        ),
        ("run_id".to_string(), Value::string(&ctx.run_id)),
        ("seq".to_string(), Value::u64(1)),
        ("span_id".to_string(), Value::string(span_id)),
        ("stage".to_string(), Value::string(STAGE)),
        ("subcommand".to_string(), Value::string(subcommand)),
        ("task_id".to_string(), Value::string(&ctx.task_id)),
        ("tier".to_string(), Value::string("L1")),
        ("tokens_in".to_string(), Value::Null),
        ("tokens_out".to_string(), Value::Null),
        ("ts_utc".to_string(), Value::string(&ctx.ts_utc)),
        ("wall_s".to_string(), num6(wall_s)),
    ])
    .to_canonical()
}

/// Emit the single run event for one pgate invocation. Never panics,
/// never affects the caller beyond a possible stderr note.
pub fn emit_run(entry_point: &str, subcommand: &str, started: Instant, exit_code: u8) {
    let wall = started.elapsed().as_secs_f64();
    let ctx = derive_ctx(entry_point);
    let line = event_line(entry_point, subcommand, exit_code, wall, cpu_seconds(), &ctx);
    let sink = sink_path();
    if let Some(parent) = sink.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let res = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&sink)
        .and_then(|mut f| {
            f.write_all(line.as_bytes())?;
            f.write_all(b"\n")
        });
    if let Err(e) = res {
        eprintln!("pgate telemetry emit failed: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed_ctx() -> Ctx {
        Ctx {
            task_id: "test-task".to_string(),
            correlation_id: "a".repeat(64),
            run_id: "b".repeat(64),
            parent_span_id: None,
            ts_utc: "2026-12-01T00:00:00.000000Z".to_string(),
        }
    }

    #[test]
    fn event_line_is_wellformed_p1_schema() {
        let line = event_line(
            "praxis-janitor/preservation-gate/src/bin/pgate.rs",
            "request",
            1,
            0.25,
            Some(0.01),
            &fixed_ctx(),
        );
        let v = crate::json::parse(&line).expect("event line must parse as JSON");
        for key in [
            "ts_utc", "correlation_id", "span_id", "parent_span_id", "seq",
            "run_id", "task_id", "entry_point", "stage", "kind", "tokens_in",
            "tokens_out", "api_calls", "cpu_s", "wall_s", "cost_amount",
            "cost_currency", "human_intervention", "outcome", "tier",
        ] {
            assert!(v.get(key).is_some(), "missing field {}", key);
        }
        assert_eq!(
            v.get("entry_point").and_then(|x| x.as_str()),
            Some("praxis-janitor/preservation-gate/src/bin/pgate.rs")
        );
        assert_eq!(v.get("kind").and_then(|x| x.as_str()), Some("run"));
        assert_eq!(v.get("outcome").and_then(|x| x.as_str()), Some("failed"));
        assert_eq!(v.get("exit_code").and_then(|x| x.as_u64()), Some(1));
        assert_eq!(v.get("tokens_in"), Some(&Value::Null));
        assert_eq!(
            v.get("span_id").and_then(|x| x.as_str()).map(|s| s.len()),
            Some(32)
        );
        assert_eq!(
            v.get("correlation_id").and_then(|x| x.as_str()).map(|s| s.len()),
            Some(64)
        );
    }

    #[test]
    fn ids_are_deterministic_for_same_ctx() {
        let a = event_line("ep", "request", 0, 0.1, None, &fixed_ctx());
        let b = event_line("ep", "request", 0, 0.1, None, &fixed_ctx());
        assert_eq!(a, b, "same inputs must produce the same event line");
    }
}
