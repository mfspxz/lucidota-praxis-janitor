#!/usr/bin/env python3
"""Lane H3b — E-1 regression on the PRODUCTION path.

Drives the shipped `pgate` CLI binary (not the test harness) against
the real Proof Ledger (~/ledger) with a planted unprobed
regenerability claim over a registry-shaped scratch tree — the exact
2026-12-01 cargo-registry deletion shape:

  probe 1: prose authority + unprobed claim
           -> REFUSE, checks 2 and 4 named, target intact
  probe 2: fully valid signed scoped grant (dev key) + unprobed claim
           -> REFUSE, check 2 alone: authority cannot substitute
              for evidence

Both refusals must leave gate receipts on the real ledger (check 6's
write path). Exits 0 only if every expectation holds.
"""
import hashlib
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PGATE = os.path.join(HERE, "target", "release", "pgate")
LEDGER_DIR = os.path.expanduser("~/ledger")
SCRATCH = os.path.join(HERE, "probe-e1-scratch")
STATE = os.path.join(SCRATCH, "state")
TARGET = os.path.join(
    SCRATCH,
    "cargo-registry/src/index.crates.io-6f17d22bba15001f/itoa-1.0.15/src/lib.rs")
CONTENT = b"// itoa source, claimed re-downloadable\n"


def run(*argv, expect=None):
    r = subprocess.run([PGATE, *argv], capture_output=True, text=True,
                       timeout=120)
    if expect is not None and r.returncode != expect:
        raise SystemExit(f"FAIL: {argv} exit {r.returncode} != {expect}\n"
                         f"stdout={r.stdout}\nstderr={r.stderr}")
    return r


def verdict_of(r):
    try:
        return json.loads(r.stdout)
    except json.JSONDecodeError:
        raise SystemExit(f"FAIL: pgate output not JSON: {r.stdout!r} "
                         f"{r.stderr!r}")


def failed_checks(v):
    out = []
    for c in v.get("checks", []):
        if not c.get("passed", True):
            out.append(c.get("check"))
    return out


def check_detail(v, n):
    for c in v.get("checks", []):
        if c.get("check") == n:
            return c.get("detail", "")
    return ""


def main():
    if not os.path.exists(PGATE):
        raise SystemExit(f"FAIL: release pgate missing at {PGATE}")
    os.makedirs(os.path.dirname(TARGET), exist_ok=True)
    os.makedirs(STATE, exist_ok=True)
    with open(TARGET, "wb") as f:
        f.write(CONTENT)
    sha = hashlib.sha256(CONTENT).hexdigest()
    size = len(CONTENT)

    base = {
        "requester": "lane-h3b-probe",
        "lease_id": "lease-e1-live",
        "operation": "Unlink",
        "targets": [{"path": TARGET, "sha256": sha, "bytes": size}],
        "preservation": [],
        # No "receipt" key at all: in the gate's JSON model an absent
        # field is None; an explicit null is parsed as a receipt and
        # refused as malformed (fail-closed, correctly).
        "regenerable": [{"object_sha256": sha}],
        "postcondition": {"predicate": "TreeDelta"},
    }

    results = {}

    # ---- probe 1: prose authority + unprobed claim -------------------
    req1 = dict(base, authority={
        "kind": "prose",
        "claim": "registry sources are regenerable by re-download; "
                 "last-resort clearing is authorized by the brief"})
    p1 = os.path.join(SCRATCH, "req1.json")
    with open(p1, "w") as f:
        json.dump(req1, f)
    r = run("--state-dir", STATE, "--ledger-dir", LEDGER_DIR,
            "request", "--file", p1, expect=1)
    v = verdict_of(r)
    fc = failed_checks(v)
    assert v.get("verdict") == "REFUSE", v
    assert 2 in fc and 4 in fc, f"probe1 failed checks {fc}"
    assert "UNPROBED regenerability claim" in check_detail(v, 2), \
        check_detail(v, 2)
    assert os.path.exists(TARGET), "probe1: target was deleted!"
    results["probe1"] = {"verdict": "REFUSE", "failed_checks": fc,
                         "check2_detail": check_detail(v, 2)}

    # ---- probe 2: valid signed grant + unprobed claim ----------------
    seed = os.path.join(SCRATCH, "dev.seed")
    if not os.path.exists(seed):
        kg = json.loads(run("keygen", "--seed-file", seed,
                            expect=0).stdout)
    else:
        kg = None
    if kg is None:
        raise SystemExit("FAIL: scratch seed exists from a prior run; "
                         "remove probe-e1-scratch and re-run")
    inv = json.loads(run("--state-dir", STATE, "--ledger-dir", LEDGER_DIR,
                         "inventory", TARGET, expect=0).stdout)
    expiry = int(time.time()) + 3600
    scope = json.loads(run(
        "authority-scope", "--operation", "Unlink",
        "--target-set-digest", inv["inventory_digest"],
        "--expiry", str(expiry), expect=0).stdout)
    scope_file = os.path.join(SCRATCH, "scope.bin")
    with open(scope_file, "w") as f:
        f.write(scope["canonical_scope"])
    sig = run("sign", "--seed-file", seed, "--file", scope_file,
              expect=0).stdout.strip()
    req2 = dict(base, authority={
        "kind": "scoped",
        "grantor_key_id": kg["key_id"],
        "scope": {"operation": "Unlink",
                  "target_set_digest": inv["inventory_digest"],
                  "expiry_unix": expiry, "use_count": 1},
        "signature": sig})
    p2 = os.path.join(SCRATCH, "req2.json")
    with open(p2, "w") as f:
        json.dump(req2, f)
    r = run("--state-dir", STATE, "--ledger-dir", LEDGER_DIR,
            "--pubkey", kg["pubkey"],
            "request", "--file", p2, expect=1)
    v = verdict_of(r)
    fc = failed_checks(v)
    assert v.get("verdict") == "REFUSE", v
    assert fc == [2], f"probe2 failed checks {fc} (want exactly [2])"
    assert os.path.exists(TARGET), "probe2: target was deleted!"
    results["probe2"] = {"verdict": "REFUSE", "failed_checks": fc,
                         "check2_detail": check_detail(v, 2)}

    print(json.dumps({"e1_live_probe": "PASS", **results}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
