# THE 69 POINTS — Rust Development, Perfected

*PRAXIS engineering standard. Modelled on the Fossil coding style page
(drwx's discipline: short rules, no exceptions without a named reason),
perfected in one specific way Fossil could not manage in C: **every point
carries its enforcement mechanism.** A rule a machine can check names the
machine. A rule no machine can check is marked JUDGMENT and is a review
obligation, not a hope.*

*Sources: the Rust Style Guide (doc.rust-lang.org/style-guide), the Rust
API Guidelines (rust-lang.github.io/api-guidelines, C-* codes), the Clippy
documentation and lint groups, Microsoft's Rust Engineering Practices,
and the Fossil Coding Style page supplied by the operator 2026-12-01.*

## I. General (1–8)

1. **The compiler is the first reviewer.** Code that needs a human to
   catch what rustc, rustfmt, or Clippy already catch is unfinished.
   *(Enforcement: CI gate, point 60.)*
2. **Warnings are errors.** A warning tolerated is a defect deferred.
   *(Enforcement: `[workspace.lints]` + `-D warnings` in CI via
   `CARGO_ENCODED_RUSTFLAGS`, never `#![deny(warnings)]` in source —
   that breaks when the toolchain adds lints.)*
3. **No silent exceptions.** Every deviation from these points carries a
   comment naming the point and the reason. An unexplained exception is
   a violation; an explained one is a design record. *(JUDGMENT)*
4. **`#[expect(lint)]`, never bare `#[allow(lint)]`, for local lint
   exceptions** — `expect` fails when the exception goes stale, so
   exceptions cannot rot in place. Always with a reason. *(rustc ≥1.81)*
5. **Make invalid states unrepresentable.** If a value must be checked
   at runtime in three places, it should have been a type. *(JUDGMENT)*
6. **Explicit over clever.** The reader's time is worth more than the
   writer's keystrokes. A construct that needs a comment to explain what
   it does should be rewritten until it doesn't. *(JUDGMENT)*
7. **Small, single-purpose functions.** A function does one thing; its
   name says what; if the name needs "and", split it. *(JUDGMENT;
   Clippy `too_many_lines` as the tripwire.)*
8. **Deterministic before generative, std before crates, existing code
   before new code.** The cheapest correct mechanism wins; escalation
   requires a stated reason. *(JUDGMENT — estate doctrine.)*

## II. Formatting (9–14)

9. **rustfmt defaults are the style.** No project-specific formatting
   taste; `rustfmt.toml` exists only for a named, recorded reason.
   *(Enforcement: `cargo fmt --all -- --check` in CI.)*
10. **Spaces, never tabs; 4-space indent; 100-column maximum line.**
    The Rust defaults — Fossil's 80-column rule, updated to the
    toolchain that enforces it. *(rustfmt)*
11. **Trailing commas in multi-line lists.** Diffs stay one-line.
    *(rustfmt)*
12. **One blank line between items; never more than two.** *(rustfmt)*
13. **Imports are vertical and grouped** — std, external, crate — one
    item per line in any list long enough to churn in merges. *(rustfmt
    with `imports_granularity` where configured; JUDGMENT otherwise.)*
14. **Formatting is never a review topic.** If a human comments on
    layout, the gate failed, not the author. Fix the gate. *(Process.)*

## III. Naming (15–21)

15. **RFC 430 casing, exactly:** types/traits/variants `UpperCamelCase`
    (acronyms are one word: `Uuid`, not `UUID`); functions/methods/
    modules/variables `snake_case`; constants/statics
    `SCREAMING_SNAKE_CASE`; lifetimes short lowercase. *(C-CASE;
    compiler + Clippy enforce.)*
16. **Conversions encode cost and ownership in the prefix:** `as_`
    free borrowed→borrowed, `to_` expensive, `into_` consuming.
    A name that lies about cost is a bug. *(C-CONV)*
17. **No `get_` prefix for getters** — except where there is exactly
    one obvious thing to get, or a checked getter pairs with an
    `_unchecked` variant. *(C-GETTER)*
18. **Iterators are `iter` / `iter_mut` / `into_iter`,** and the
    iterator type's name matches the method that produces it.
    *(C-ITER, C-ITER-TY)*
19. **Consistent word order across a crate's API** — the same verb in
    the same position for the same operation everywhere. *(C-WORD-ORDER;
    JUDGMENT)*
20. **Feature names carry no placeholder words** (no `use-`, no
    `-support`, no `with-`). A feature name states what it enables.
    *(C-FEATURE)*
21. **Names are greppable.** Wide-scope names are distinctive enough to
    find with one search; the same value keeps the same name in every
    scope; different values never share a name. *(Fossil §6, carried
    over verbatim in spirit; JUDGMENT)*

## IV. Documentation & comments (22–28)

22. **Every public item has a rustdoc comment sufficient to use it
    correctly without reading its body** — Fossil's header-comment rule
    ("re-implementable from the comment alone") applied to the public
    surface. *(Enforcement: `#![warn(missing_docs)]`)*
23. **Function docs state the failure contract:** `# Errors`, `# Panics`,
    `# Safety` sections wherever any of the three can occur. Absence of
    the section is a claim that it cannot happen. *(C-FAILURE; JUDGMENT)*
24. **Every public item carries a runnable example,** and examples use
    `?`, never `unwrap` or `try!`. An example that cannot fail teaches
    a lie. *(C-EXAMPLE, C-QUESTION-MARK; doc-tests run in CI.)*
25. **Comments explain why, never what.** The code says what. A comment
    restating the code is deleted on sight. *(JUDGMENT)*
26. **Comments are professional, grammatical, complete sentences,**
    English, no profanity, no innuendo — Fossil §1, unchanged. Comment
    lines ≤80 columns even where code may run to 100. *(Style Guide;
    JUDGMENT)*
27. **Crate-level docs are thorough** — purpose, one example, feature
    flags, MSRV — and `Cargo.toml` carries the full common metadata.
    *(C-CRATE-DOC, C-METADATA)*
28. **No commented-out code in committed source.** History is the
    archive; the file is the present. Dead code is deleted, not
    embalmed. *(JUDGMENT; `dead_code` lint for the machine part.)*

## V. Types & API design (29–38)

29. **Eagerly implement the common traits** — `Debug` on every public
    type without exception; `Clone`, `Eq`, `Hash`, `Default`, `Copy`
    wherever semantics allow. *(C-COMMON-TRAITS, C-DEBUG)*
30. **Conversions go through the standard traits** — `From`, `AsRef`,
    `AsMut` — not ad-hoc methods, except where the trait cannot express
    the fallibility or cost. *(C-CONV-TRAITS)*
31. **Newtypes for distinct meanings.** Two `u64`s that must never be
    swapped are two types. IDs, hashes, and amounts are never bare
    primitives in a public signature. *(C-NEWTYPE)*
32. **No bare `bool` or `Option` arguments that hide meaning** — an
    enum or a dedicated type names the choice at the call site.
    *(C-CUSTOM-TYPE)*
33. **Flags are `bitflags`, not enums or bool tuples.** *(C-BITFLAG)*
34. **Complex construction goes through a builder;** constructors stay
    `new` / `with_*` / `from_*` and never do I/O. *(C-BUILDER)*
35. **`#[must_use]` on every result whose ignoring is a bug** —
    futures, `Result`-like returns, builders. *(Clippy
    `must_use_candidate`; compiler enforces once annotated.)*
36. **Public types that may grow are `#[non_exhaustive]`.** Future
    proofing is a default, not a rescue operation. *(C-FUTURE)*
37. **Types are `Send` + `Sync` unless there is a named reason they
    cannot be** — and the reason is documented on the type.
    *(C-SEND-SYNC)*
38. **Generic readers/writers take `R: Read` / `W: Write` by value;**
    functions accept the most general borrowed form (`&str`, `&[T]`,
    `&Path`) and take ownership only when they must store or consume.
    *(C-RW-VALUE; JUDGMENT)*

## VI. Ownership & memory (39–44)

39. **Borrow by default; clone is a design decision.** Every `clone()`
    in a hot path can answer "why not a reference?" — `Cow` when
    ownership is genuinely conditional. *(Clippy `redundant_clone`,
    `clone_on_copy`; JUDGMENT for the rest.)*
40. **No large objects or arrays as automatic variables.** Fossil's
    stack rule: big buffers live on the heap, behind a `Box`/`Vec`,
    owned by a named structure. *(JUDGMENT; Clippy `large_stack_arrays`
    where enabled.)*
41. **Minimum practical scope for every binding** — Fossil §6. A
    variable declared before it is needed is a lifetime bug waiting.
    *(Clippy `needless_late_init` family.)*
42. **Constants are `const`;** compile-time values are never `static`
    or runtime-initialized without a stated reason. *(Clippy
    `missing_const_for_fn` as tripwire.)*
43. **Interior mutability is a last resort with a comment** — `Cell`,
    `RefCell`, `Mutex` inside a type means the ownership design failed
    somewhere; say where and why it is contained. *(JUDGMENT)*
44. **Drop is not a transaction.** Cleanup that can fail returns
    `Result` from an explicit `close`/`flush`/`commit`; `Drop` does
    best-effort only and never panics. *(JUDGMENT)*

## VII. Error handling (45–50)

45. **Errors are values: `Result` and `?`.** Panics are for violated
    invariants, not for expected failure. *(JUDGMENT; Clippy
    `panic` restriction lint where enabled.)*
46. **Libraries expose typed errors** (`thiserror` enums, meaningful,
    well-behaved: `Error` + `Display`, no leaked internals);
    **binaries aggregate** (`anyhow` with context at every boundary).
    *(C-GOOD-ERR)*
47. **`unwrap` is forbidden in production paths;** `expect` only for a
    true invariant, with the invariant stated in its message. Tests are
    exempt — a panic there is the failure signal. *(Clippy
    `unwrap_used`, with `allow-unwrap-in-tests` in clippy.toml.)*
48. **No error is swallowed.** A `let _ =` on a `Result`, an empty
    catch arm, or a logged-and-forgotten error is a defect; if ignoring
    is correct, the comment proves it. *(Clippy `let_underscore_must_use`;
    JUDGMENT)*
49. **Error messages never contain raw internals for the caller** —
    agent- and user-facing text is curated; the raw cause rides in the
    error chain, not the headline. *(JUDGMENT — Arcade ErrorKind lesson,
    Sun Eater C1.)*
50. **Retryability is part of the error type,** not the caller's guess:
    the error states whether it can be retried and after how long.
    *(Estate ErrorKind contract, Sun Eater C1/C2.)*

## VIII. Unsafe (51–55)

51. **`#![forbid(unsafe_code)]` in every crate that does not need it.**
    The default state of the estate is no unsafe. *(Manifest lint.)*
52. **Every `unsafe` block is minimal and carries a `// SAFETY:`
    comment** proving the invariants it relies on, in terms a reviewer
    can check without reading the whole crate. *(JUDGMENT; Clippy
    `undocumented_unsafe_blocks`.)*
53. **Every `unsafe fn` documents its `# Safety` contract** — the
    preconditions the caller must uphold, stated as checkable claims.
    *(Clippy `missing_safety_doc`; point 23.)*
54. **Unsafe is wrapped in a safe abstraction immediately.** Raw
    pointers never cross a module boundary; FFI surfaces are one thin
    module per foreign library. *(JUDGMENT)*
55. **Unsafe code is Miri-tested and fuzzed where input-driven.**
    Untested unsafe is unproven unsafe, and unproven is UNKNOWN.
    *(CI: `cargo +nightly miri test` on the unsafe crates.)*

## IX. Concurrency & async (56–59)

56. **No lock is held across `.await`.** Ever. Restructure or snapshot
    the data first. *(Clippy `await_holding_lock`.)*
57. **Structured concurrency:** spawned tasks are owned, joined, or
    explicitly detached with a named reason; background work has a
    cancellation path. Orphan tasks are leaks. *(JUDGMENT)*
58. **Channels before shared state;** shared state before locks; locks
    before lock-free cleverness — each step up that ladder is justified
    by a measurement, not a preference. *(JUDGMENT)*
59. **No blocking calls in async contexts** — blocking work goes to
    `spawn_blocking` or a dedicated thread, named as such.
    *(Clippy `blocking` guidance; JUDGMENT.)*

## X. Testing & verification (60–64)

60. **The merge gate is four commands, always:** `cargo fmt --check`,
    `cargo clippy --all-targets --all-features -- -D warnings`,
    `cargo test`, `cargo audit` (+ `cargo deny check` where a
    deny.toml exists). Nothing merges red. *(CI.)*
61. **Tests test behaviour, one behaviour per test,** named
    `unit_scenario_expected`. Implementation-coupled tests that break
    on refactor are deleted and rewritten at the boundary. *(JUDGMENT)*
62. **Property tests for anything with an invariant** — parsers,
    serializers, arithmetic, state machines — and a regression test for
    every fixed bug, committed with the fix. *(proptest; process.)*
63. **Performance claims are measurements:** release build, disclosed
    conditions, a named baseline, wall/CPU recorded. An unmeasured
    optimization is a rumour. *(Estate doctrine; criterion where it
    matters.)*
64. **Feature combinations are tested,** not assumed: `--no-default-
    features`, `--all-features`, and the MSRV build all pass in CI.
    *(cargo-hack; CI.)*

## XI. Dependencies & build (65–69)

65. **Every dependency is a liability with a justification** — license,
    maintenance state, transitive weight, unsafe surface — recorded
    when added. Prefer std, then an established crate, then a thin
    binding; never a rewrite of a working ecosystem crate. *(Ordinary
    Rust Test; cargo-deny.)*
66. **`Cargo.lock` is committed and builds use `--locked`** for
    binaries and shipped artifacts; MSRV is declared (`rust-version`)
    and honoured. *(CI.)*
67. **Features are additive and minimal:** no default feature that pulls
    a runtime, a network stack, or a second implementation of an
    existing capability. One canonical implementation per capability;
    products compose, they do not fork. *(Estate doctrine; cargo-hack.)*
68. **Build scripts do no surprises:** no network, no clock, no
    environment sniffing that changes semantics — builds are
    reproducible or they are broken. *(JUDGMENT; CI rebuild check.)*
69. **The tree is always buildable from a clean checkout with the
    documented commands alone.** If it needs a wiki page of manual
    steps, the build is the bug. *(CI clean-build job.)*

---

*Status: PRAXIS standard v1, 2026-12-01. Amendments follow the PRAXIS
doctrine: a point changes when evidence — a failure it allowed or a cost
it imposed without benefit — is recorded against it, never on taste.*
