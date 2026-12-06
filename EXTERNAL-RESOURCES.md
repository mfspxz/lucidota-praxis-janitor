# EXTERNAL RESOURCES — PRAXIS × JANITOR §2 Inventory

Probe date: 2026-12-01 (America/Vancouver). Method: one minimal metadata probe per
resource through its own estate CLI/route, timed, no retries, $0 spent, no estate
data transmitted (prompts were the literal word "ping" where a completion was
unavoidable — in practice every completion probe failed before or at the provider).
Ladder: DISCOVERED → ACCESSIBLE → FREE → QUOTA → CURRENTLY AVAILABLE → VERIFIED
(Zack's Exchange standard). "Quota measured" = a number returned by the provider
in today's probe; everything else is ASSERTED (docs/skill notes/history) and
labelled as such. Credential values were never read or recorded — names/scopes only.

## Headline

Only **three** resources passed an actual authenticated invocation from this
sandbox today: **Groq, Cerebras, NVIDIA NIM** (models lists). The dominant
failure class is not the providers — it is this sandbox's egress/credential
policy: several registered credentials are not available to the sandbox
(authd 403), and plain-urllib routes die in the egress proxy (tunnel 403).
A configured connector is therefore proven, again, not to be a functioning resource.

## Per-resource results

| Resource | Route | Ladder status (evidence) | Operations | Quota | Probe latency | Failure conditions observed | Cost |
|---|---|---|---|---|---|---|---|
| **Groq** | custom.legacy-groq CLI → api.groq.com | **VERIFIED** — authenticated `GET /models` returned 12 models (llama-prompt-guard, gpt-oss-20b/120b, qwen3.6/3.8, whisper-large-v3 + turbo, orpheus TTS, allam-2-7b) | Chat completions, transcription (whisper), TTS | FREE asserted (provider free tier, per-model RPM/TPD); **not measured** today | 1.01 s (CLI incl. startup) | Cloudflare bot protection requires browser-like UA (CLI sets it); free-tier 429s under burst | $0 (free tier) |
| **Cerebras** | custom.legacy-cerebras CLI → api.cerebras.ai | **VERIFIED** — authenticated `GET /models` returned 2 models (gpt-oss-120b, qwen-3.8-27b) | Fast chat completions | FREE asserted (free tier); **not measured** | 0.95 s | Small catalogue; qwen-3.8-27b is a reasoning model (content may land in reasoning field); one transient models-list timeout seen historically | $0 (free tier) |
| **NVIDIA NIM** | custom.legacy-nvidia-nim CLI → integrate.api.nvidia.com | **VERIFIED** — authenticated `GET /v1/models` returned a large catalogue incl. embedding models (nemotron-3.5-embed-1b/8b, nv-embedqa) and chat models (nemotron-3-ultra, kimi, gemma-3, mistral-large) | Chat completions, embeddings, reranking/safety models | FREE asserted (NIM free credits/tier); **not measured** | 0.71 s | Catalogue churns (model ids appear/retire); reasoning models answer in reasoning field | $0 (free tier/credits) |
| **Mistral** | local-mistral skill → api.mistral.ai | ACCESSIBLE + provider reached; **not currently available** — probe completion returned **HTTP 429** (stopped there per rule, no retry) | Chat completions on free-tier models; estate has a free-model cycling router (`mistral_router.py`) with per-model token buckets | FREE asserted; quota numbers asserted from provider 429 headers in the skill's 2026-10-10 matrix; today's 429 is *measured rate-limit behaviour*, not a quota number | 1.18 s (to 429) | Free tier is tight; 429 → park-until-reset discipline required | $0 (free "Experiment" tier) |
| **Exchange** (lucidota-exchange, own worker) | `GET /v1/health`, `GET /v1/capacity` at lucidota-exchange.cutecity.workers.dev | DISCOVERED + historically verified (2026-10-07: /v1/health ok, v0.6.11, 32 resources); **CURRENTLY AVAILABLE: UNKNOWN today** — both probes failed before reaching it | Governed multi-provider completion pool, capacity reporting | Historical: Kilo 10 RPM marked `basis="asserted"`, measured headroom 0 in Oct — i.e. quota was ASSERTED even then; nothing measured today | 0.23 s / 0.19 s (to failure) | **Egress proxy tunnel 403** for workers.dev hosts from this sandbox shell — the Exchange cannot be reached by this route at all | $0 (own infrastructure + pooled free tiers) |
| **ai-router** (own worker) | local-ai-router CLI → ai-router.cutecity.workers.dev `GET /v1/models` | DISCOVERED; **availability UNKNOWN today** | OpenAI-compatible failover routing across free providers | UNKNOWN (asserted: aggregates free tiers) | 0.32 s (to failure) | Same egress tunnel 403 (its CLI uses plain urllib, not the surrogate transport that worked for Groq/Cerebras/NIM) | $0 |
| **BlinkInbox** | custom.legacy-blinkinbox CLI `bb me` → api.blinkinbox.club | Route ACCESSIBLE (provider answered), **credential REJECTED** — HTTP 401 `invalid_api_key` ("invalid or revoked") | Disposable inboxes, OTP extraction (`bb create/list/messages/otp`) | Would have been MEASURED (plan/limits/usage endpoint) — not obtained, key dead | 0.92 s (to 401) | Registered key is invalid/revoked; needs re-registration before any use | $0 spent; plan cost unknown |
| **DeepSeek** | custom.legacy-deepseek → api.deepseek.com | ACCESSIBLE (connector + credential registered); **availability UNKNOWN** — models-list probe died in egress tunnel 403; the bundled verify script's second step is a *billed* completion and was deliberately not run | Chat completions (deepseek-v4-pro, deepseek-flash), search CLI | PAID balance model — **not free**; no quota measured | 0.20 s (to failure) | Egress tunnel 403 from sandbox; paid-only (any real invocation bills) | $0 spent; per-token pricing applies |
| **Cohere** | local-cohere skill → api.cohere.com | DISCOVERED; **availability UNKNOWN** — tiny trial chat died in TCP connect (egress) before reaching provider | Chat completions, embeddings (cohere-embed.py) | FREE **trial** key asserted (skill: "free trial, not production"); trial quotas not measured | 0.41 s (to failure) | Egress connect failure from sandbox; trial-key limits tight | $0 (trial) |
| **OpenRouter** | local-openrouter skill → openrouter.ai | DISCOVERED; **availability UNKNOWN** — models list response truncated mid-body by the egress proxy (IncompleteRead); the purpose-built probe tool hit authd 403 (credential not available to sandbox) | Unified inference, 458 models, `:free` subset | FREE asserted: 50 requests/day on `:free` models, $0 purchased (skill note); not measured | 1.25 s (models, failed); 0.11 s (probe, authd 403) | Two different transports fail two different ways from this sandbox | $0 (free tier) |
| **Gemini Enterprise / Gemini API** | local-gemini-enterprise `ge models` | DISCOVERED; **availability UNKNOWN** — probe failed *locally*: the `ge` venv lacks the `google.oauth2` module, provider never reached | Gemini inference, enterprise search, Deep Research, agent platform | ASSERTED (Oct 2026): ~200 assistant queries/day, 10 Deep Research/day on a **31-day Plus trial started Oct 2026 — that trial window has very likely lapsed by 2026-12-01**, so FREE status is doubtful/UNKNOWN | 0.27 s (local failure) | Local tooling dependency broken; trial expiry unconfirmed | $0 spent; paid after trial |
| **Cloudflare** | custom.legacy-cloudflare CLIs → api.cloudflare.com | ACCESSIBLE (connector registered, extensive CLI surface: workers, D1, KV, R2, Workers AI); **availability UNKNOWN today** — KV ns-list probe failed at the credential-surrogate step (authd policy) before reaching Cloudflare | Workers/D1/KV/R2 administration, Workers AI inference, deploys | Platform quotas asserted (Workers free tier etc.); not measured | 0.12 s (to failure) | Credential not available to this sandbox session via that CLI path | $0 spent; usage-based beyond free tiers |
| **Notion External Agents** | custom.legacy-notion-external-agents CLI → api.notion.com | ACCESSIBLE (registered); **not verifiable from sandbox** — authd 403: "credentials are not available to the sandbox; use the connector's privsep tool" | Notion API via external-agent credential | UNKNOWN | 0.11 s (to failure) | Sandbox credential policy, not a provider failure | $0 |
| **Mem0 MCP** | custom.mem0-mcp client → mcp.mem0.ai | ACCESSIBLE (registered); **not verifiable from sandbox** — same authd 403 on `list-tools` handshake | Hosted MCP memory: search/add/update/delete memories | UNKNOWN | 0.14 s (to failure) | Sandbox credential policy | $0 |
| **Scram app API** | custom.scram helper → dev.scramapps.com app host | DISCOVERED; **not verifiable from sandbox** — failed at credential-surrogate step; also no defined app endpoint name is known, so even a delivered probe would be of limited meaning | App-defined endpoints only (no platform API exists) | UNKNOWN | 0.10 s (to failure) | Sandbox credential policy; Scram publishes no platform API | $0 |
| **Decodo** (Web Data API) | custom.legacy-decodo CLIs → data.decodo.com | DISCOVERED + ACCESSIBLE (registered); **deliberately not probed** — every documented operation (scrape/search/map/crawl) is a per-request billed call and no free metadata endpoint is documented, so availability stays UNKNOWN rather than spend money to check | Web scrape, search (google/bing/ddg), site map, crawl | UNKNOWN; per-request pricing asserted | — (not probed) | Wrong-host history: api.decodo.com 404s everything; data.decodo.com is correct | Per-request (not spent) |
| **PixelLab MCP** | custom.pixellab | DISCOVERED only — **not connected** (no API token registered) | Pixel-art generation MCP | UNKNOWN | — | No credential | — |
| **Secure Vault website logins** | credentials list (names only) | DISCOVERED only as *API* resources: Hugging Face, Kaggle, Reddit, Substack logins exist, but they are website username/password logins, not API credentials; no safe API probe exists from them | (HF/Kaggle could offer API access under separate tokens — none registered) | UNKNOWN | — | Login ≠ API access | $0 |
| **Platform connectors** (system, connected per connector index) | Gmail, Google Calendar/Contacts/Docs/Drive/Forms/Sheets/Slides/Tasks, Slack, GitHub, Notion (system), Dropbox, Canva, Figma, Replit, Facebook, Instagram, Messenger, Threads, Muse Mail | ACCESSIBLE by platform attestation (connected; not individually probed — they are Muse-managed and probing each would waste rate limits for no §2 signal) | Productivity/data surfaces; **Google Drive is the JANITOR §10 offsite-replication route** and the disk-offload destination | Platform quotas asserted | — | Connector health is platform-managed; verify per-task before relying | $0 marginal |

## Empirical suitability for PRAXIS/JANITOR workloads (§2)

**Verified today — plan against these:**

- **Adversarial review / second opinions on non-confidential material** → Groq
  (volume) and Cerebras (speed; only 2 models). Both answered authenticated
  calls in ~1 s. Suitable for reviewing *public or already-published* material,
  generated code that contains no secrets, and documentation drafts.
- **Comparative analysis / benchmarking** → Groq + Cerebras + NVIDIA NIM give
  three independent free routes *right now*, which is what makes comparative
  benchmarking honest: same prompt, three providers, measured latency/quality.
- **Documentation retrieval & research offload (public docs/specs)** → NIM's
  catalogue (embedding models included) supports local-index + external-embed
  experiments; Groq/Cerebras suit summarisation of *public* documentation.
- **Embeddings** → NVIDIA NIM is the only verified route with embedding models
  in its live catalogue — consistent with the standing SOUL routing
  (embeddings via NIM, volume via Groq, generation DeepSeek-first — but note
  DeepSeek is **paid and unverified today**, so that routing leg currently
  rests on assertion, not measurement).

**Reachable but rate-limited — use with pacing:**

- **Mistral free tier** — provider answered, credential works, bucket was full
  (429). The estate's token-bucket router is the right shape; schedule
  low-rate work, never bursts, never retry into a 429.

**Not empirically usable today — do not plan against them:**

- Exchange and ai-router (own workers!) are unreachable from this sandbox
  route (egress tunnel 403). Until a working route is restored, the governed
  pool is a *configured* resource, not a *functioning* one — the exact
  confusion §2 forbids. This is the single highest-value fix in this inventory.
- BlinkInbox needs a fresh key (401 revoked). Gemini Enterprise needs its
  local tooling fixed *and* its trial status re-established (likely lapsed).
  OpenRouter/Cohere/DeepSeek/Cloudflare/Notion-ext/Mem0/Scram are blocked by
  sandbox credential policy or egress, not by the providers — a privsep-tool
  route may verify them, but that was outside this lane's one-probe scope.

**Must stay local regardless of verification status:**

- Anything carrying secrets, credential material, operator personal data,
  ledger/memory contents, or unpublished estate source — external inference
  is egress, and no free tier's terms change that.
- All deterministic work — counting, searching, hashing, deduplication,
  parsing, validation (§2 and the Computational Competence directive):
  external generative APIs are never the right tool, verified or not.
- JANITOR's inventory, preservation and resource-governance loops: they are
  local-state machinery; external resources may *store replicas* (Drive)
  but must never be the system of record.

## Cost ledger for this inventory

$0.00 spent. Zero billed invocations. One 429 (Mistral, stopped). One 401
(BlinkInbox). Every other failure was transport or sandbox policy, recorded
above with its exact mode.
