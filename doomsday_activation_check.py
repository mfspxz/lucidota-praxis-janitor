#!/usr/bin/env python3
"""DOOMSDAY activation dependency checker — deterministic, stdlib only.

Annex G / Secret Level Activation Rule: DOOMSDAY reconciliation activates
ONLY when Louisiana, Wreck, Gate 4 and active-release verification satisfy
their existing closure contracts. This checker is the executable predicate
for that dependency. It is invoked by the existing hook layer
(~/hooks/scripts/doomsday-activation.sh); it is not a daemon or scheduler.

Predicate (fail-closed, per programme): a closure receipt exists at
  doomsday-activation/receipts/<programme>.json
with status == "CLOSED", a non-empty evidence list whose paths all exist,
and test_exit == 0 where a test was named. Anything else is PENDING
(UNKNOWN) — partial signals (e.g. the Louisiana gate-freeze signature)
are reported as partial evidence and NEVER promote a predicate.

Exit codes: 0 = not ready, 2 = all four closed & not yet activated,
3 = already activated (marker present). Stdout is one JSON object.
Every non-dry run atomically refreshes doomsday-activation/status.json.
"""
import json, os, sys
from datetime import datetime, timezone

BASE = os.path.expanduser("~/workspace/praxis-janitor/doomsday-activation")
RECEIPTS = os.path.join(BASE, "receipts")
MARKER = os.path.join(BASE, "ACTIVATED.json")
STATUS = os.path.join(BASE, "status.json")
PROGRAMMES = ["louisiana", "wreck", "gate4", "release-verification"]

# Partial signals: real existing evidence, reported for visibility only.
PARTIALS = {
    "louisiana": ["~/workspace/OPERATION-LOUISIANA/receipts/GATE-FREEZE-RECORD.md.sig"],
    "release-verification": ["~/workspace/sun-eater/closure-matrix.jsonl"],
}

def expand(p):
    return os.path.expanduser(p)

def check_programme(name):
    path = os.path.join(RECEIPTS, name + ".json")
    partial = [expand(p) for p in PARTIALS.get(name, []) if os.path.exists(expand(p))]
    if not os.path.isfile(path):
        return {"programme": name, "state": "PENDING", "receipt": None,
                "partial_evidence_present": partial,
                "reason": "no closure receipt — UNKNOWN, not closed"}
    try:
        with open(path) as f:
            r = json.load(f)
    except Exception as e:
        return {"programme": name, "state": "PENDING", "receipt": path,
                "partial_evidence_present": partial,
                "reason": f"receipt unparseable: {e}"}
    ev = r.get("evidence") or []
    missing = [p for p in ev if not os.path.exists(expand(p))]
    ok = (r.get("status") == "CLOSED" and ev and not missing
          and r.get("test_exit", 0) == 0)
    return {"programme": name, "state": "CLOSED" if ok else "PENDING",
            "receipt": path, "partial_evidence_present": partial,
            "evidence_checked": ev, "evidence_missing": missing,
            "reason": "closure receipt verified against evidence paths" if ok
                      else "receipt present but predicate not satisfied (status/evidence/test_exit)"}

def main():
    dry = "--dry-run" in sys.argv
    results = [check_programme(p) for p in PROGRAMMES]
    activated = os.path.isfile(MARKER)
    ready = all(r["state"] == "CLOSED" for r in results)
    out = {"checked_ts": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
           "directive": "~/workspace/praxis-janitor/OPERATION-DOOMSDAY-DIRECTIVE.md",
           "directive_sha256": "321ee3fd4c913a96b148599b6de0af92f6527d284dd3bf13c239cd475814e87a",
           "programmes": results, "all_closed": ready, "activated": activated}
    if not dry:
        os.makedirs(RECEIPTS, exist_ok=True)
        tmp = STATUS + ".tmp"
        with open(tmp, "w") as f:
            json.dump(out, f, indent=2)
        os.replace(tmp, STATUS)
    print(json.dumps(out))
    if activated:
        return 3
    return 2 if ready else 0

if __name__ == "__main__":
    sys.exit(main())
