#!/bin/bash
# gate-guard.sh — preservation-gate wiring for destructive call sites.
# Lane H3b activation, integration point 2 (JANITOR / disk-campaign
# call sites) of ~/workspace/praxis-janitor/preservation-gate/README.md.
# Sourced by the campaign scripts in this directory. Provides gated_rm.
#
# gated_rm <path>... — every removal becomes a DestructionRequest to
# the preservation gate. A file is removed ONLY on a gate PERMIT
# followed by a successful `pgate execute` (which re-derives the
# target set, consumes the permit, and unlinks). Any refusal — or a
# missing gate binary — keeps the file and returns 1. There is no
# force path and no bypass flag.
#
# Authority: if $PGATE_AUTHORITY_FILE names a file holding a signed
# authority JSON object (scoped grant or class policy), it is
# presented verbatim. Otherwise the request presents prose authority
# naming the caller, which the gate refuses by name (check 4); the
# Drive copy is a remote destination the local gate cannot corroborate
# (checks 2/3). Under current estate law (2026-12-01: deletion
# authority revoked estate-wide, no signed class policies exist) every
# gated_rm therefore REFUSES and keeps the file. That fail-closed
# posture is the intended activation state, not a malfunction: when
# the operator signs authority and a remote-destination resolver
# lands, the same call sites permit without code changes here beyond
# setting PGATE_AUTHORITY_FILE.
#
# Directory targets: refused by name in this wrapper (a directory
# claim binds to its subtree inventory digest and is built explicitly
# by the operator tooling, not by a campaign cleanup path).

PGATE_BIN="${PGATE_BIN:-$HOME/workspace/praxis-janitor/preservation-gate/target/release/pgate}"
PGATE_STATE="${PGATE_STATE:-$HOME/.local/state/preservation-gate}"
PGATE_LEDGER="${PGATE_LEDGER:-$HOME/ledger}"
PGATE_REQUESTER="${PGATE_REQUESTER:-disk-offload-campaign}"

gated_rm() {
  local target rc verdict permit lease reqfile
  lease="gated-rm-$$-$RANDOM"
  for target in "$@"; do
    [ -e "$target" ] || continue
    if [ -d "$target" ]; then
      echo "GATE-REFUSED (directory target; explicit request required): $target" >&2
      return 1
    fi
    if [ ! -x "$PGATE_BIN" ]; then
      echo "GATE-REFUSED (pgate binary missing at $PGATE_BIN): $target" >&2
      return 1
    fi
    mkdir -p "$PGATE_STATE"
    reqfile="$PGATE_STATE/req-$$.json"
    PGATE_TARGET="$target" PGATE_REQ_OUT="$reqfile" \
    PGATE_LEASE="$lease" PGATE_REQUESTER_V="$PGATE_REQUESTER" \
      python3 - <<'PYEOF'
import hashlib, json, os
target = os.environ["PGATE_TARGET"]
h = hashlib.sha256()
size = 0
with open(target, "rb") as f:
    for chunk in iter(lambda: f.read(1 << 20), b""):
        h.update(chunk)
        size += len(chunk)
auth_file = os.environ.get("PGATE_AUTHORITY_FILE")
if auth_file and os.path.exists(auth_file):
    authority = json.load(open(auth_file))
else:
    authority = {"kind": "prose",
                 "claim": "disk-offload campaign gated_rm call site; "
                          "upload verified by the campaign script"}
req = {
    "requester": os.environ["PGATE_REQUESTER_V"],
    "lease_id": os.environ["PGATE_LEASE"],
    "operation": "Unlink",
    "targets": [{"path": target, "sha256": h.hexdigest(), "bytes": size}],
    "authority": authority,
    "preservation": [],
    "regenerable": [],
    "postcondition": {"predicate": "TreeDelta"},
}
with open(os.environ["PGATE_REQ_OUT"], "w") as f:
    json.dump(req, f)
PYEOF
    if [ ! -f "$reqfile" ]; then
      echo "GATE-REFUSED (request build failed): $target" >&2
      return 1
    fi
    verdict="$("$PGATE_BIN" --state-dir "$PGATE_STATE" \
      --ledger-dir "$PGATE_LEDGER" request --file "$reqfile" 2>/dev/null)"
    rc=$?
    if [ $rc -ne 0 ]; then
      echo "GATE-REFUSED: $target kept — $(printf '%s' "$verdict" | python3 -c 'import json,sys
try:
  v=json.load(sys.stdin)
  failed=[str(c["check"]) for c in v.get("checks",[]) if not c.get("passed",True)]
  print("failed checks: " + ",".join(failed))
except Exception:
  print("verdict unparseable")' 2>/dev/null)" >&2
      return 1
    fi
    permit="$(printf '%s' "$verdict" | python3 -c 'import json,sys
print(json.load(sys.stdin).get("permit",{}).get("permit_id",""))' 2>/dev/null)"
    if [ -z "$permit" ]; then
      echo "GATE-REFUSED (PERMIT without permit id): $target" >&2
      return 1
    fi
    if ! "$PGATE_BIN" --state-dir "$PGATE_STATE" \
        --ledger-dir "$PGATE_LEDGER" execute --permit "$permit" \
        --requester "$PGATE_REQUESTER" --lease "$lease" >/dev/null 2>&1; then
      echo "GATE-REFUSED (execute failed): $target" >&2
      return 1
    fi
    echo "GATE-PERMITTED and removed: $target"
  done
  return 0
}
