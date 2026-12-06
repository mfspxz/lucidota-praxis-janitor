# DOOMSDAY activation dependency — registered 2026-12-01 (operator order, side chat 89893ae2)

Trigger: existing hook layer, hook id `doomsday-activation` (60s poll),
script `~/hooks/scripts/doomsday-activation.sh`, deterministic checker
`~/workspace/praxis-janitor/doomsday_activation_check.py`. No new daemon,
scheduler or agent. State: `status.json` here + claim file in ~/hooks/state.
Both live under ~ and survive VM replacement; hook definitions persist in
~/hooks/definitions.

## How a programme closes its predicate (existing receipt-drop pattern)
Drop one JSON receipt in `receipts/`, named exactly:
`louisiana.json` · `wreck.json` · `gate4.json` · `release-verification.json`

{"programme": "<name>", "status": "CLOSED",
 "evidence": ["~/workspace/.../existing-receipt-or-report.md", ...],
 "test_exit": 0, "closed_ts": "<UTC ISO>", "actor": "<lane/chat>"}

Checker requires: status CLOSED, non-empty evidence, every evidence path
exists, test_exit 0. Anything else = PENDING (UNKNOWN). Partial evidence
(e.g. Louisiana GATE-FREEZE-RECORD.md.sig, sun-eater closure-matrix.jsonl)
is reported in status.json and never promotes a predicate.

## On satisfaction
Hook wakes a worker in the main chat ONCE (claim lease 6h; ACTIVATED.json
marker + disable_after_run make it exactly-once). The worker independently
re-verifies the four receipts against their evidence, appends the ledger
activation entry, writes ACTIVATED.json, then executes DOOMSDAY Annex G
reconciliation steps 1-13. If re-verification fails: no activation, ledger
alert, claim lease expiry re-arms the trigger.
