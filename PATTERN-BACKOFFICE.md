# PRAXIS PATTERN — The Backoffice (harvested from Fossil, 2026-12-01)

*Source: Fossil technical documentation, "The Fossil Backoffice"
(fossil-scm.org, Fossil 2.29), supplied by the operator 2026-12-01.
Status: harvested pattern, not yet implemented in JANITOR.*

## The pattern

Background work with no latency requirement is done by **short-lived
processes spawned by ordinary foreground activity**, never by a daemon:

1. After each foreground request, the server checks whether background
   work is due. If yes, and no worker holds the lease, it spawns one.
2. **Serialization + rate limiting live in one lease record inside the
   repository database itself** (Fossil: the `backoffice` CONFIG entry —
   four integers: current pid, current lease expiry, next pid, next
   lease expiry). The store being maintained holds the fence for its
   own maintenance.
3. **The next worker pre-registers.** A process that finds the lease
   held becomes "next", sleeps until the current lease expires, then
   promotes itself. A third arrival exits immediately. At most two
   processes ever exist; usually zero.
4. **Idle cost is zero.** No traffic → no processes, no memory, no
   process-table slots. A busy repository has one running almost
   always; a quiet one, for a minute after each access.
5. **Upgrade = replace the binary.** No daemon lifecycle to manage;
   new workers pick up the new executable within one lease period.
6. Rate limit is a lease constant (Fossil: 60 s, `BKOFCE_LEASE_TIME`),
   not a scheduler.

## Why it matters here

- It is the estate's own doctrine, independently arrived at: event-
  driven, no daemon-per-function, no polling cron (AGENTS.md event-wave
  chaining; eventd "events primary, crons backstop-only").
- The lease shape is the same primitive as **ref-lease-queue** (claim +
  lease + fencing + heartbeat) — the estate's only complete durable job
  store, which Sun Eater P10 composed for cancellation/termination.
  Fossil's contribution is the *placement*: the lease lives in the
  maintained store, and the *next-holder pre-registration*, which our
  queue does not do.
- JANITOR's maintenance work is exactly backoffice-shaped: inventory
  refresh, resource-series sampling, preservation checks, digest-style
  reporting — low priority, no tight latency, naturally triggered by
  the activity it maintains. When JANITOR gets its execution layer
  (§19 step 3+), this pattern is the default shape to evaluate before
  any daemon or cron is proposed.

## Limits, stated by Fossil itself

- Automatic backoffice does not work on some systems (OpenBSD, cause
  unknown) — a request-triggered spawn depends on the host's process
  model cooperating.
- Work that must happen on a deadline (daily digest on an idle server)
  still needs one external nudge; Fossil accepts a cron backstop for
  exactly that case, which matches the estate's backstop-only rule.
- The lease guarantees are void if processes are killed out-of-band;
  Fossil detects stale pids rather than trusting the record.

## Application candidates (unevaluated)

1. JANITOR periodic maintenance (above).
2. Hypertimeline ingest housekeeping — already eventd-shaped; compare
   before adopting.
3. Any future Fossil-hosted estate repository gets this for free —
   sync, digests, and repo optimization are built into the binary now
   being compiled in ~/workspace/fossil/.
