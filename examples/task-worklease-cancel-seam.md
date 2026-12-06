# TASK BRIEF — worklease/cancel seam 5.5 fix verification (demonstration assignment)

Verify the dogfood wave-2 finding 5.5 fix in the guardwire-graph
worklease/cancel seam (organelles/crates/guardwire-graph/src/worklease.rs,
receipts.rs, bin/dispatcher.rs) once the cargo registry sources are
restored, and re-run the prepared proof harness
(sun-eater/integration/scratch/dogfood-w2-fix55/run-fix55-tests.sh,
cases B1–B5 plus the enforcement-coverage harness at 80/80).

Acceptance criteria (executable predicates):
- B1: cancel replay against a Queued (post-cancel) item writes no token,
  records at most one intent per epoch, and the item's next attempt
  survives without a fresh cancel.
- B2: a planted pre-fix "none" token is refused at consumption with a
  receipted Denied.
- B3: a foreign principal's replayed cancel is refused (exit 2) before
  any cancellation_request is written.
- B4: live-lease cancel replay inside the kill grace yields exactly one
  cancellation_request and a byte-identical token.
- B5: a never-claimed Queued item takes an intent-only cancel that then
  principal-binds against a foreign cancel.
- Enforcement harness re-run: 80/80 assertions PASS against the rebuilt
  binary.

Prohibitions: no git commits; no destructive git operations; no
deletions; no Drive uploads; scratch state only — never the live
dogfood state; do not claim the fix verified on any evidence weaker
than the harness output above.
