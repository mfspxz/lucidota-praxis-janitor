//! pgate — the preservation gate CLI (Fossil Backoffice pattern: a
//! short-lived process spawned by the operation; no daemon).
//!
//! Subcommands:
//!   request   --file req.json            evaluate a DestructionRequest
//!                                        -> PERMIT (exit 0) or REFUSE (exit 1)
//!   verify    --permit <id>              read-only permit inspection
//!   execute   --permit <id> --requester <p> --lease <l>
//!                                        consume a permit and execute
//!   probe-ledger                         read-only ledger liveness probe
//!   inventory <path>...                  gate inventory of paths (JSON)
//!   authority-scope --operation <op> --target-set-digest <hex>
//!                   --expiry <unix> [--use-count 1]
//!                                        print the canonical scope bytes
//!                                        for external wsig signing
//!   keygen    --seed-file <path>         create a dev keypair (refuses
//!                                        to overwrite an existing file)
//!   sign      --seed-file <path> --file <path>
//!                                        wsig1-sign a file's exact bytes
//!
//! Global flags (before the subcommand):
//!   --state-dir <dir>     permit store + freeze flag
//!                         (default $PGATE_STATE_DIR or ~/.local/state/preservation-gate)
//!   --ledger-dir <dir>    Proof Ledger directory (default ~/ledger)
//!   --pubkey <hex>        registered grantor public key (repeatable)
//!   --pubkey-file <path>  file containing a hex public key (repeatable;
//!                         default: ~/workspace/proof-ledger/WSIG_PUBKEY
//!                         when present)
//!   --copy-root <path>    extra copy-index root (repeatable)
//!   --now <unix>          override the clock (testing)
//!   --ledger-max-age <s>  liveness policy bound (default 7200)
//!   --permit-ttl <s>      permit lifetime (default 300)

use preservation_gate::ed25519;
use preservation_gate::gate::{ExecOutcome, Gate, GateConfig, KeyRegistry};
use preservation_gate::inventory;
use preservation_gate::json::{self, Value};
use preservation_gate::ledger;
use preservation_gate::model::{DestructionRequest, Operation, Scope};
use preservation_gate::sha2::{hex_decode, hex_encode};
use preservation_gate::timeutil;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

struct Cli {
    state_dir: PathBuf,
    ledger_dir: PathBuf,
    pubkeys: Vec<String>,
    pubkey_files: Vec<PathBuf>,
    copy_roots: Vec<PathBuf>,
    now: Option<i64>,
    ledger_max_age: i64,
    permit_ttl: i64,
    rest: Vec<String>,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/hatch".to_string()))
}

fn parse_cli(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli {
        state_dir: std::env::var("PGATE_STATE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home().join(".local/state/preservation-gate")),
        ledger_dir: home().join("ledger"),
        pubkeys: Vec::new(),
        pubkey_files: Vec::new(),
        copy_roots: Vec::new(),
        now: None,
        ledger_max_age: 7200,
        permit_ttl: 300,
        rest: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let take = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| format!("missing value for {}", a))
        };
        match a.as_str() {
            "--state-dir" => cli.state_dir = PathBuf::from(take(&mut i)?),
            "--ledger-dir" => cli.ledger_dir = PathBuf::from(take(&mut i)?),
            "--pubkey" => cli.pubkeys.push(take(&mut i)?),
            "--pubkey-file" => cli.pubkey_files.push(PathBuf::from(take(&mut i)?)),
            "--copy-root" => cli.copy_roots.push(PathBuf::from(take(&mut i)?)),
            "--now" => cli.now = Some(take(&mut i)?.parse().map_err(|_| "bad --now")?),
            "--ledger-max-age" => {
                cli.ledger_max_age = take(&mut i)?.parse().map_err(|_| "bad --ledger-max-age")?
            }
            "--permit-ttl" => {
                cli.permit_ttl = take(&mut i)?.parse().map_err(|_| "bad --permit-ttl")?
            }
            _ => {
                cli.rest = args[i..].to_vec();
                return Ok(cli);
            }
        }
        i += 1;
    }
    Ok(cli)
}

fn build_gate(cli: &Cli) -> Result<Gate, String> {
    let mut keys = KeyRegistry::new();
    // Default: the estate's published wsig verifying key.
    let default_pub = home().join("workspace/proof-ledger/WSIG_PUBKEY");
    let mut files = cli.pubkey_files.clone();
    if files.is_empty() && default_pub.exists() {
        files.push(default_pub);
    }
    for f in &files {
        let text = fs::read_to_string(f)
            .map_err(|e| format!("cannot read pubkey file {}: {}", f.display(), e))?;
        keys.add_pubkey_hex(text.trim())?;
    }
    for hex in &cli.pubkeys {
        keys.add_pubkey_hex(hex)?;
    }
    let mut config = GateConfig::new(cli.state_dir.clone(), cli.ledger_dir.clone());
    config.keys = keys;
    config.copy_index_roots = cli.copy_roots.clone();
    config.ledger_max_age_secs = cli.ledger_max_age;
    config.permit_ttl_secs = cli.permit_ttl;
    Ok(Gate::new(config))
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        if a == name {
            return iter.next().cloned();
        }
    }
    None
}

fn print_json(v: &Value) {
    println!("{}", v.to_canonical());
}

fn err_exit(msg: &str) -> u8 {
    eprintln!("pgate: {}", msg);
    2
}

fn run() -> u8 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_cli(&args) {
        Ok(c) => c,
        Err(e) => return err_exit(&e),
    };
    let rest = &cli.rest;
    let cmd = match rest.first() {
        Some(c) => c.as_str(),
        None => {
            eprintln!("usage: pgate [global flags] <request|verify|execute|probe-ledger|inventory|authority-scope|keygen|sign> ...");
            return 2;
        }
    };
    let sub = &rest[1..];
    let now = cli.now.unwrap_or_else(timeutil::now_unix);

    match cmd {
        "request" => {
            let file = match flag_value(sub, "--file") {
                Some(f) => f,
                None => return err_exit("request requires --file <request.json>"),
            };
            let text = match fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return err_exit(&format!("cannot read request: {}", e)),
            };
            let value = match json::parse(&text) {
                Ok(v) => v,
                Err(e) => return err_exit(&format!("request JSON invalid: {}", e)),
            };
            let req = match DestructionRequest::from_value(&value) {
                Ok(r) => r,
                Err(e) => return err_exit(&format!("request invalid: {}", e)),
            };
            let gate = match build_gate(&cli) {
                Ok(g) => g,
                Err(e) => return err_exit(&e),
            };
            let digest = req.digest();
            let verdict = gate.evaluate(&req, now);
            let is_permit = verdict.is_permit();
            print_json(&verdict.to_value(&digest));
            if is_permit {
                0
            } else {
                1
            }
        }
        "verify" => {
            let permit_id = match flag_value(sub, "--permit") {
                Some(p) => p,
                None => return err_exit("verify requires --permit <id>"),
            };
            let gate = match build_gate(&cli) {
                Ok(g) => g,
                Err(e) => return err_exit(&e),
            };
            match gate.verify_permit(&permit_id, now) {
                Ok(v) => {
                    let ok = v.get("consumed").and_then(|x| x.as_bool()) == Some(false)
                        && v.get("expired").and_then(|x| x.as_bool()) == Some(false)
                        && v.get("digest_matches_now").and_then(|x| x.as_bool()) == Some(true);
                    print_json(&v);
                    if ok {
                        0
                    } else {
                        1
                    }
                }
                Err(e) => err_exit(&e),
            }
        }
        "execute" => {
            let permit_id = match flag_value(sub, "--permit") {
                Some(p) => p,
                None => return err_exit("execute requires --permit <id>"),
            };
            let requester = match flag_value(sub, "--requester") {
                Some(r) => r,
                None => return err_exit("execute requires --requester <principal>"),
            };
            let lease = match flag_value(sub, "--lease") {
                Some(l) => l,
                None => return err_exit("execute requires --lease <lease-id>"),
            };
            let gate = match build_gate(&cli) {
                Ok(g) => g,
                Err(e) => return err_exit(&e),
            };
            match gate.execute(&permit_id, &requester, &lease, now) {
                ExecOutcome::Executed {
                    postcondition_passed,
                    receipt_id,
                } => {
                    print_json(&Value::obj(vec![
                        ("outcome".to_string(), Value::string("executed")),
                        (
                            "postcondition".to_string(),
                            Value::string(if postcondition_passed { "pass" } else { "FAIL" }),
                        ),
                        (
                            "receipt_id".to_string(),
                            receipt_id.map(|r| Value::string(&r)).unwrap_or(Value::Null),
                        ),
                    ]));
                    if postcondition_passed {
                        0
                    } else {
                        1
                    }
                }
                ExecOutcome::Refused { reason } => {
                    print_json(&Value::obj(vec![
                        ("outcome".to_string(), Value::string("refused")),
                        ("reason".to_string(), Value::string(&reason)),
                    ]));
                    1
                }
            }
        }
        "probe-ledger" => {
            let report = ledger::probe_liveness(&cli.ledger_dir, cli.ledger_max_age, now);
            print_json(&Value::obj(vec![
                ("alive".to_string(), Value::Bool(report.alive)),
                (
                    "age_secs".to_string(),
                    report.age_secs.map(Value::i64).unwrap_or(Value::Null),
                ),
                (
                    "last_seq".to_string(),
                    report.last_seq.map(Value::u64).unwrap_or(Value::Null),
                ),
                ("ledger_file".to_string(), Value::string(&report.ledger_file)),
                ("reason".to_string(), Value::string(&report.reason)),
            ]));
            if report.alive {
                0
            } else {
                1
            }
        }
        "inventory" => {
            let mut entries = Vec::new();
            for path in sub {
                match inventory::walk_inventory(&PathBuf::from(path)) {
                    Ok(mut e) => entries.append(&mut e),
                    Err(e) => return err_exit(&e),
                }
            }
            entries.sort_by(|a, b| a.path.cmp(&b.path));
            let digest = inventory::inventory_digest(&entries);
            print_json(&Value::obj(vec![
                (
                    "entries".to_string(),
                    Value::Arr(entries.iter().map(|e| e.to_value()).collect()),
                ),
                ("inventory_digest".to_string(), Value::string(&digest)),
            ]));
            0
        }
        "authority-scope" => {
            let op = match flag_value(sub, "--operation")
                .and_then(|s| Operation::from_str(&s))
            {
                Some(o) => o,
                None => return err_exit("authority-scope requires --operation <Operation>"),
            };
            let digest = match flag_value(sub, "--target-set-digest") {
                Some(d) => d,
                None => return err_exit("authority-scope requires --target-set-digest <hex>"),
            };
            let expiry: i64 = match flag_value(sub, "--expiry")
                .and_then(|s| s.parse().ok())
            {
                Some(e) => e,
                None => return err_exit("authority-scope requires --expiry <unix>"),
            };
            let use_count: u32 = flag_value(sub, "--use-count")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            let scope = Scope {
                operation: op,
                target_set_digest: digest,
                expiry_unix: expiry,
                use_count,
            };
            let bytes = scope.canonical_bytes();
            print_json(&Value::obj(vec![
                (
                    "canonical_scope".to_string(),
                    Value::string(&String::from_utf8_lossy(&bytes)),
                ),
                (
                    "scope_digest".to_string(),
                    Value::string(&preservation_gate::sha2::sha256_hex(&bytes)),
                ),
            ]));
            0
        }
        "keygen" => {
            let seed_file = match flag_value(sub, "--seed-file") {
                Some(f) => f,
                None => return err_exit("keygen requires --seed-file <path>"),
            };
            if PathBuf::from(&seed_file).exists() {
                return err_exit("seed file already exists — refusing to overwrite a key");
            }
            let mut seed = [0u8; 32];
            use std::io::Read;
            match fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed)) {
                Ok(()) => {}
                Err(e) => return err_exit(&format!("cannot draw randomness: {}", e)),
            }
            if let Err(e) = fs::write(&seed_file, hex_encode(&seed)) {
                return err_exit(&format!("cannot write seed file: {}", e));
            }
            let pk = ed25519::public_key_from_seed(&seed);
            print_json(&Value::obj(vec![
                ("key_id".to_string(), Value::string(&ed25519::key_id(&pk))),
                ("pubkey".to_string(), Value::string(&hex_encode(&pk))),
                ("seed_file".to_string(), Value::string(&seed_file)),
            ]));
            0
        }
        "sign" => {
            let seed_file = match flag_value(sub, "--seed-file") {
                Some(f) => f,
                None => return err_exit("sign requires --seed-file <path>"),
            };
            let file = match flag_value(sub, "--file") {
                Some(f) => f,
                None => return err_exit("sign requires --file <path>"),
            };
            let seed_hex = match fs::read_to_string(&seed_file) {
                Ok(t) => t,
                Err(e) => return err_exit(&format!("cannot read seed file: {}", e)),
            };
            let seed_bytes = match hex_decode(seed_hex.trim()) {
                Ok(b) if b.len() == 32 => b,
                _ => return err_exit("seed file must contain 32 bytes of hex"),
            };
            let mut seed = [0u8; 32];
            seed.copy_from_slice(&seed_bytes);
            let data = match fs::read(&file) {
                Ok(d) => d,
                Err(e) => return err_exit(&format!("cannot read file to sign: {}", e)),
            };
            let (pk, sig) = ed25519::sign(&seed, &data);
            println!("{}", ed25519::format_wsig1(&pk, &sig));
            0
        }
        other => err_exit(&format!("unknown subcommand: {}", other)),
    }
}

fn main() -> ExitCode {
    // Lane B telemetry: exactly one P1-schema run event per invocation,
    // emitted after the work, whatever its outcome. Best-effort — it
    // never changes the verdict, output, or exit code.
    let started = std::time::Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let subcommand = parse_cli(&args)
        .ok()
        .and_then(|c| c.rest.first().cloned())
        .unwrap_or_else(|| "none".to_string());
    let code = run();
    preservation_gate::telemetry::emit_run(
        "praxis-janitor/preservation-gate/src/bin/pgate.rs",
        &subcommand,
        started,
        code,
    );
    ExitCode::from(code)
}
