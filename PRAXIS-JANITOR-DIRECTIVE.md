---
Operator: Zachary Cameron
Date: 2026-12-01
Classification: Permanent Infrastructure
Directive body sha256: 8d45c54c215977c47ecefc2e0106ee2ad3ca1d7f4693e93728f1d01c88b870eb
Note: sha256 covers the directive body below this header, exactly as written before the header was prepended.
---

You're describing something considerably better than a coding standards document. You're describing an empirically informed engineering control plane that makes good engineering practices an intrinsic property of every task.

The terminology you're looking for includes:

| Discipline               | What the system should know                            |
| ------------------------ | ------------------------------------------------------ |
| Language idioms          | How competent developers write that language           |
| Programming paradigms    | Functional, imperative, declarative, actor-based, etc. |
| Architectural patterns   | How the components should be organized                 |
| Domain conventions       | Accepted practices within that technical domain        |
| Interface contracts      | How interacting systems communicate                    |
| Engineering standards    | Correctness, testing, security, maintainability        |
| Operational hygiene      | Resource management, backups, observability            |
| Data stewardship         | Provenance, preservation, integrity, lifecycle         |
| Engineering epistemology | How the system establishes that its work is correct    |

I'd make this another permanent knowledge graph alongside Pain, Manuals and Capabilities.

Operation PRAXIS encompasses engineering knowledge and standards. Operation JANITOR encompasses operational and data hygiene. Both become permanent subsystems, not temporary campaigns.

Here's the directive.

# OPERATION PRAXIS × JANITOR
## The Perpetual Engineering Excellence Directive

**Classification:** Permanent Infrastructure
**Authority:** Operator
**Execution:** Immediate
**Disposition:** Continuous, adaptive, deterministic wherever possible.

---

## 0. Mission

Transform the estate into a self-observing, evidence-driven engineering environment that systematically produces correct, maintainable, resource-efficient, recoverable software.

Engineering excellence shall no longer depend upon an agent remembering to behave competently.

Data preservation shall no longer depend upon an agent remembering that data is valuable.

Resource management shall no longer depend upon discovering that the filesystem is full.

Best practices shall no longer be vague suggestions contained in prompts.

These properties must become executable infrastructure.

The objective is not to produce another collection of reports, manuals, dashboards, proposed architectures or disconnected reference implementations.

The objective is to make the entire estate better at engineering, continuously and measurably.

## 1. Standing doctrine

Preserve and extend the existing Lucidota architecture.

- 95/5 deterministic/generative execution.
- One canonical implementation per capability.
- Governor/worker separation.
- Proven / Unknown / Disproven epistemology.
- Typed contracts and refusal states.
- Receipts for consequential operations.
- Local-first, offline-capable architecture.
- External services used deliberately through governed interfaces.
- No silent fallbacks.
- No fabricated completion.
- No discretionary destruction of information.

Reuse existing organelles, registries, graph infrastructure, empirical stores, schedulers, ledgers and enforcement machinery.

Do not create parallel implementations where suitable canonical capabilities already exist.

## 2. USE THE EXTERNAL COMPUTATIONAL RESOURCES

The estate possesses external APIs and computational resources for a reason.

Discover and inventory all currently authorized external resources through the existing Exchange, configuration, capability registry and resource inventories.

Establish their actual availability, supported operations, authorization scopes, quotas, pricing, latency and failure conditions.

Where appropriate, USE THEM.

Offload independent research, comparative analysis, documentation retrieval, adversarial review, benchmarking and other suitable workloads through the governed resource pool.

Do not needlessly consume local context, storage, compute or operator attention when authorized external resources can perform equivalent work economically.

Do not use expensive generative inference for deterministic counting, searching, validation, copying, hashing, deduplication or parsing.

Do not confuse a configured API with a functioning API. Verify actual invocations.

Record resource consumption, cost, results, failures and empirical suitability.

External processing must respect confidentiality, authorization, data-egress restrictions and spending limits. Never transmit secrets or protected source material merely because an external endpoint is available.

External APIs are resources, not architectural dependencies required for local operation.

## 3. Establish the PRAXIS Graph

Create a canonical, queryable engineering knowledge substrate integrated with the existing Pain Graph, Manuals, Capability Registry and Empirical Memory.

PRAXIS shall represent:

- Language specifications and idioms.
- Programming paradigms.
- Architectural and design patterns.
- Domain-specific engineering conventions.
- Official documentation.
- API and protocol contracts.
- Library-specific practices.
- Security requirements.
- Testing methodologies.
- Performance engineering.
- Build and release engineering.
- Dependency management.
- Observability.
- Data integrity and durability.
- Resource management.
- Operational reliability.
- Known anti-patterns.
- Known failure mechanisms.
- Applicable engineering standards.

Every knowledge record must include provenance, applicability, version constraints, verification status, authority, and relationships to relevant capabilities and failure mechanisms.

Distinguish mandatory requirements from recommendations, preferences and disputed practices.

A popular recommendation is not automatically correct.

A best practice in one environment may be an anti-pattern in another.

## 4. Engineering Context Envelope

Every engineering task must acquire an appropriate machine-readable context envelope before mutation begins.

Resolve:

1. The operator's actual requested outcome.
2. Task scope, acceptance criteria and prohibitions.
3. Repository identity and canonical implementation.
4. Worktree identity, branch, revision and dirty state.
5. Existing concurrent work and ownership boundaries.
6. Programming language, edition, compiler and toolchain.
7. Frameworks, libraries and pinned dependencies.
8. Architectural layer and programming paradigm.
9. Capability being created, changed or integrated.
10. Existing implementations of that capability.
11. Its callers, consumers and downstream dependencies.
12. Its upstream dependencies and communication interfaces.
13. Internal documentation and binding manuals.
14. Official documentation for interacting components.
15. Relevant language idioms and domain conventions.
16. Applicable Pain Graph failure classes.
17. Applicable security and operational constraints.
18. Existing tests, fixtures and acceptance batteries.
19. Predicted resource consumption.
20. Preservation and rollback requirements.

The envelope must be scoped to what is relevant.

Do not dump entire repositories, manuals or documentation corpora into agent context.

Build indexed retrieval and deterministic applicability resolution.

Invalidate cached context when its underlying revisions, dependencies, contracts or policies change.

The system should know what is relevant without repeatedly paying an LLM to rediscover it.

## 5. Resolve engineering practice contextually

For each task, resolve applicable rules across:

TASK → REPOSITORY → WORKTREE → LANGUAGE → PARADIGM → ARCHITECTURE → CAPABILITY → INTERFACE → DEPENDENCY → DOMAIN → ENVIRONMENT.

Examples:

A Rust concurrent worker must receive the applicable Rust ownership and synchronization conventions, cancellation semantics, lease contracts, concurrency failure mechanisms and repository-specific requirements.

A SQLite persistence operation must receive the applicable transaction, durability, WAL, locking, migration and crash-recovery constraints.

An HTTP integration must receive the actual API version, schema, authorization requirements, retry semantics, rate limits, idempotency requirements and upstream error taxonomy.

A filesystem mutation must receive the preservation, ownership, atomicity, allocation and recovery requirements applicable to that filesystem.

Do not prescribe generic practices irrespective of context.

Resolve conflicting requirements according to operator authority, binding policy, actual interface contracts and verified technical constraints.

Never silently resolve a material contradiction by guessing.

## 6. Documentation intelligence

Treat documentation as a versioned engineering dependency.

Acquire authoritative documentation for relevant languages, libraries, APIs, protocols and tooling.

Prefer primary sources, source code, specifications and executable examples.

Use authorized external APIs and parallel research resources for acquisition where economical.

Index and cache acquired documentation with source identity, version, acquisition date and digest.

Connect documentation records to the precise capabilities, dependency versions and interfaces they govern.

Detect documentation drift.

Detect obsolete recommendations.

Detect deprecated interfaces.

Detect undocumented assumptions.

Convert mechanically enforceable requirements into deterministic checks.

Do not repeatedly retrieve unchanged documentation.

## 7. Pain-to-prevention compilation

Pain Graph knowledge must become executable prevention.

For every sufficiently understood failure mechanism, determine:

- Conditions under which it occurs.
- Observable precursors.
- Relevant capabilities and interfaces.
- Preventative constraints.
- Detection mechanisms.
- Recovery mechanisms.
- Executable negative tests.
- Evidence necessary to prove mitigation.

Generate deterministic guards, validators, regression cases and acceptance predicates wherever possible.

A failure record is not mitigated merely because a proposed solution exists.

A failure class is not closed merely because one component test passes.

Require demonstrated enforcement on the applicable execution path.

Feed newly observed engineering failures into the same substrate.

The estate must become progressively harder to break in ways it has already encountered.

## 8. Establish JANITOR

JANITOR is permanent infrastructure responsible for the lifecycle, integrity, preservation and resource footprint of the engineering estate.

It is not a deletion agent.

It is not an occasional cleanup task.

It is not a shell script that wakes up when the disk is already full.

JANITOR continuously maintains an accurate inventory of:

- Source code.
- Git objects and repository metadata.
- Uncommitted changes.
- Untracked development files.
- Development transcripts and terminal logs.
- Build artifacts.
- Temporary directories.
- Agent workspaces.
- Dependency caches.
- Databases and transaction journals.
- Evidence and verification artifacts.
- Snapshots and backups.
- Downloaded upstream resources.
- Generated deliverables.
- Unknown or unattributed files.

Track ownership, provenance, physical allocation, logical size, lifecycle state, reproducibility and preservation requirements.

Unknown provenance is a preservation condition, not a deletion condition.

## 9. Adaptive resource governance

Do not introduce arbitrary fixed free-space thresholds.

Determine actual safe operating capacity through continuous measurement and empirical prediction.

Account for:

- Filesystem type and allocation semantics.
- Physical versus logical storage.
- Copy-on-write amplification.
- Reflinks and shared extents.
- Filesystem data and metadata capacity.
- Database and WAL growth.
- Concurrent builds.
- Temporary extraction requirements.
- Build amplification.
- Background logging.
- Backup throughput.
- Atomic-write requirements.
- Recovery requirements.
- Inode availability.
- Memory and swap pressure.
- CPU and network saturation.
- Prediction uncertainty.

For each admitted workload, estimate its peak incremental resource demand and reserve capacity against other admitted workloads.

Continuously recalibrate using actual measurements.

Calculate time to exhaustion under observed growth rates.

Account for the time needed to safely throttle, suspend, checkpoint or evacuate workloads.

Maintain sufficient resources to perform those protective operations.

If a workload's resource requirements are unknown, measure them under bounded conditions before admitting unrestricted execution.

When safe execution cannot be established, defer or refuse new work without destroying existing data.

Adaptation may change resource allocation. It may not weaken preservation or authorization policy.

## 10. Development records are first-class assets

Development logs are not garbage.

Agent transcripts are not garbage.

Failed attempts are not garbage.

Uncommitted source is not garbage.

Historical evidence is not garbage.

Implement continuous durable capture and authorized offsite replication of:

- Operator directives.
- Agent execution transcripts.
- Tool calls and results.
- Terminal input and output.
- Errors and crashes.
- Source mutations.
- Git diffs and repository state.
- Build and test results.
- Decision records.
- Verification receipts.
- Recovery and reconciliation activity.

Preserve ordering, timestamps, identities and causal relationships.

Use sequence numbers, durable cursors and gap detection.

Capture must survive agent termination, browser disconnection and service restarts.

Protect raw records locally. Apply necessary confidentiality controls to external replication.

Stream incrementally. Do not repeatedly assemble enormous local archives merely to upload incremental changes.

Verify remote bytes and completeness independently.

A successful upload response is not sufficient proof of recoverability.

Exercise restoration.

## 11. Build hygiene and artifact lifecycle

Every generated artifact must have a known owner, generating operation, lifecycle and reproducibility classification.

Reuse compatible build caches and existing artifact stores.

Do not indiscriminately share incompatible build outputs.

Prevent uncontrolled duplication of target directories, dependencies, cloned repositories, extracted archives and intermediate outputs.

Use content-addressed storage or suitable deduplication where appropriate.

Preserve provenance and reference integrity.

Use isolated worktrees with explicit ownership.

Prevent concurrent agents from silently overwriting each other's work.

Avoid unnecessary full rebuilds.

Measure build footprint and incremental amplification.

Scratch spaces must be registered, attributable and managed throughout their lifecycle.

Completed work must not leave unidentified garbage scattered throughout the estate.

## 12. Preservation and deletion authority

NO autonomous deletion of operator data, source code, Git history, development logs, evidence, unknown files or unverified backups.

Never reinterpret disk pressure as deletion authority.

Never use filename patterns alone to determine whether material is disposable.

A candidate may be eligible for authorized reclamation only when its identity, ownership, reproducibility, dependencies, preservation status and lack of active use have been established.

Where deletion is explicitly authorized by binding operator policy:

- Generate the exact candidate manifest.
- Revalidate identity immediately before mutation.
- Verify the applicable preservation and recovery requirements.
- Execute only within the authorized scope.
- Record the operation and resulting resource recovery.

Anything uncertain remains untouched.

The governor must not expand its own deletion authority.

## 13. Canonical source preservation

Continuously inventory every repository and development tree, including trees that are not Git repositories.

Identify canonical source, branch divergence, dirty state, untracked files, unpublished commits, submodules and incomplete integrations.

Protect Git metadata, object history and working changes.

Preserve work before risky mutations, migrations or worktree removal.

Use verified snapshots or incremental replication that do not introduce unbounded local storage amplification.

Do not automatically push secrets or confidential code to unauthorized destinations.

Do not confuse committed source with backed-up source.

Do not confuse backed-up source with recoverable source.

Demonstrate restoration of representative dirty worktrees and untracked source.

## 14. Engineering execution lifecycle

Integrate the following lifecycle into the actual task admission and execution machinery:

OBSERVE → RESOLVE → RETRIEVE → VALIDATE → RESERVE → EXECUTE → VERIFY → PRESERVE → RECONCILE → LEARN.

Before execution:

- Resolve applicable context and authority.
- Retrieve relevant engineering knowledge.
- Check contracts and known failure modes.
- Establish resource safety.
- Preserve existing work.
- Establish logging and evidence capture.

During execution:

- Enforce scope.
- Observe resource consumption.
- Capture consequential events.
- Apply deterministic guards.
- Respond to cancellation and resource pressure.
- Preserve intermediate work.

After execution:

- Verify actual acceptance criteria.
- Run relevant tests and quality gates.
- Verify affected interfaces.
- Reconcile artifacts and resource reservations.
- Preserve source, evidence and logs.
- Update empirical observations.

Do not declare completion until applicable postconditions are established.

## 15. Quality gates

Select quality gates according to the task's actual risk and applicability.

Available gates must include:

- Formatting and language idiom checks.
- Compiler diagnostics.
- Static analysis.
- Type and schema validation.
- Dependency and license checks.
- Security analysis.
- Unit and integration tests.
- Property-based tests.
- Fuzz testing.
- Differential testing.
- Concurrency tests.
- Crash and restart tests.
- Adversarial negative tests.
- Contract compatibility.
- Reproducible builds.
- Performance regression detection.
- Documentation consistency.
- Independent effect verification.

Do not run every conceivable test against every trivial mutation.

Determine the relevant gate set using typed applicability rules, dependency relationships, impact analysis, empirical evidence and task risk.

Never hardcode passing test counts as the definition of success.

Do not prevent additional legitimate tests merely because a baseline expects a historical count.

## 16. Empirical adaptation

Measure whether the system's engineering decisions actually improve outcomes.

Track:

- Defect recurrence.
- First-pass acceptance rates.
- Regression rates.
- Build resource amplification.
- Resource prediction accuracy.
- Storage-related interruption frequency.
- Recovery success.
- Log continuity.
- Documentation freshness.
- External API reliability and cost.
- Task completion latency.
- Unnecessary computation.
- Failed prevention mechanisms.
- False-positive enforcement.

Adapt scheduling, resource estimates, retrieval, testing selection and execution strategy using measured results.

Do not allow adaptive behavior to mutate binding operator requirements.

A learned optimization that violates an invariant is a rejected optimization.

## 17. Make it permanent

Integrate PRAXIS and JANITOR into existing services, the governor, task admission, execution machinery, empirical memory and Proof Ledger.

Use supervised deterministic services and event-driven execution.

No discretionary LLM involvement in routine resource management, backup verification, log shipping, artifact inventory or mechanical quality checks.

Services must restart automatically, resume from durable state and reconcile interrupted operations.

The estate must retain its operational hygiene when no agent is actively supervising it.

Do not implement a dashboard instead of the underlying machinery.

## 18. Mandatory adversarial acceptance

Demonstrate the integrated system under controlled failure conditions:

1. Concurrent builds with rapidly increasing storage demand.
2. Unexpected build amplification.
3. Filesystem metadata pressure.
4. Backup endpoint failure.
5. Interrupted external uploads.
6. Incorrect success responses.
7. Corrupted remote artifacts.
8. Agent and supervisor termination.
9. Host restart during active work.
10. Uncommitted and untracked source recovery.
11. Development log continuity across failures.
12. Unauthorized deletion attempts.
13. Unknown-file preservation.
14. Conflicting worktree mutations.
15. Dependency and documentation version drift.
16. Incorrect API assumptions.
17. Repeated previously observed Pain Graph failures.
18. External API quota exhaustion.
19. Stale resource predictions.
20. Independent verification of completed tasks.

Test bounded resource exhaustion in isolated environments. Do not deliberately exhaust the live development VM.

Produce executable regression tests and durable receipts.

## 19. Delivery order

First, protect the estate and establish accurate resource visibility.

Second, discover and integrate existing capabilities.

Third, establish deterministic lifecycle management and continuous preservation.

Fourth, implement the Engineering Context Envelope and PRAXIS knowledge integration.

Fifth, enforce the applicable engineering lifecycle on real production tasks.

Sixth, adversarially test the composed system.

Finally, independently verify and promote demonstrated capabilities through the existing closure matrix.

Parallelize dependency-independent work through authorized external and internal resources.

Keep Sun Eater operational subject to resource admission. Do not allow concurrent integration to corrupt canonical work.

Preserve every existing asset throughout this operation.

## 20. Definition of done

Success is not a newly created PRAXIS directory.

Success is not a JANITOR report.

Success is not a collection of proposed best practices.

Success is a demonstrably improved estate in which engineering tasks automatically receive relevant knowledge, respect actual constraints, consume resources responsibly, preserve development history, prevent known failures and produce independently verifiable outcomes.

The system must be able to demonstrate what it learned, what it prevented, what it preserved, what it consumed and why its engineering decisions were justified.

Every improvement must become reusable infrastructure.

**Build the machinery that makes building machinery better.**

Execute.

### The larger opportunity

You've effectively got six complementary knowledge substrates now:

| Substrate        | Fundamental question |
| ---------------- | -------------------- |
| Pain             | What goes wrong?     |
| Manuals          | What must happen?    |
| Capabilities     | What can we do?      |
| Praxis           | How should we do it? |
| Context          | What applies here?   |
| Empirical Memory | What actually works? |

JANITOR protects the environment in which all six operate.

The important design decision I've made here is contextual applicability rather than universal checklists. Otherwise, you'd build an absurdly expensive bureaucracy that reads seventeen manuals before changing a variable name.

The target is an engineering system that gets more competent, economical and reliable with use. Not merely an AI that writes more code.

U have drive access
