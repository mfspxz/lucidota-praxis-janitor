#!/usr/bin/env python3
"""PRAXIS x JANITOR - Engineering Context Envelope resolver v1.

Deterministic resolver for the 20-item envelope defined in
CONTEXT-ENVELOPE.md (schema v1). No LLM calls, no inference: every item
is resolved by an indexed lookup, a bounded read, or a native command
against its authoritative source, or it is reported UNRESOLVED /
UNKNOWN with the reason named. Statuses per item follow the schema's
per-item on-unknown rule:

  RESOLVED        value obtained from the authoritative source
  UNKNOWN-BLOCK   resolution attempted, value unknown, schema says BLOCK
  UNKNOWN-PROCEED resolution attempted, value unknown, schema says PROCEED
  UNRESOLVED      no working resolver mechanism exists for this item yet

Invalidation is by source revision (hash / HEAD / boot_id), never TTL.
Stable ids are sha256 of canonical JSON (estate rule, AGENTS.md).

Usage:
  context_resolver.py --task-file BRIEF.md [--task-id ID]
                      --repo PATH [--crate RELPATH]
                      [--capability NAME | --capability-id HEX]
                      [--pain-class AM-04] [--out ENVELOPE.json]
"""
import argparse, hashlib, json, os, re, subprocess, sys
from datetime import datetime, timezone

HOME = os.path.expanduser("~")
WS = os.path.join(HOME, "workspace")
REGISTRY = os.path.join(WS, "capability-registry", "registry.jsonl")
INVENTORY = os.path.join(WS, "praxis-janitor", "janitor-inventory.jsonl")
TAXONOMY = os.path.join(WS, "sun-eater", "pain-taxonomy.jsonl")
SERIES = os.path.join(WS, "praxis-janitor", "resource-series.jsonl")
EXTRES = os.path.join(WS, "praxis-janitor", "EXTERNAL-RESOURCES.md")
SOUL = os.path.join(HOME, "SOUL.md")
RESOLVER_ID = "context_resolver.py/1.0"

BLOCK, PROCEED = "BLOCK", "PROCEED"


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canon(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"))


def run(cmd, timeout=60, cwd=None, env_extra=None):
    env = dict(os.environ)
    env["GIT_OPTIONAL_LOCKS"] = "0"
    if env_extra:
        env.update(env_extra)
    try:
        p = subprocess.run(cmd, capture_output=True, text=True,
                           timeout=timeout, cwd=cwd, env=env)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return None, "", "TIMEOUT after %ss" % timeout
    except FileNotFoundError as e:
        return None, "", "NOTFOUND: %s" % e


def item(value, status, source, revision, by, invalidates, on_unknown, note=None):
    d = {"value": value, "status": status, "source": source,
         "source_revision": revision, "resolved_by": by,
         "invalidates_on": invalidates, "on_unknown": on_unknown}
    if note:
        d["note"] = note
    return d


def load_jsonl(path):
    out = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line:
                out.append(json.loads(line))
    return out


def inventory_lookup(path):
    """Bounded scan of the JANITOR inventory index for one exact path."""
    if not os.path.exists(INVENTORY):
        return None
    with open(INVENTORY) as f:
        for line in f:
            if ('"path": "%s"' % path) in line or ('"path":"%s"' % path) in line:
                try:
                    return json.loads(line)
                except json.JSONDecodeError:
                    continue
    return None


def parse_lock_versions(lockpath):
    versions = {}
    if not os.path.exists(lockpath):
        return versions
    cur = None
    with open(lockpath) as f:
        for line in f:
            m = re.match(r'\[\[package\]\]', line)
            if m:
                cur = {}
                continue
            m = re.match(r'name = "([^"]+)"', line)
            if m and cur is not None:
                cur["name"] = m.group(1)
            m = re.match(r'version = "([^"]+)"', line)
            if m and cur is not None and "name" in cur:
                versions.setdefault(cur["name"], []).append(m.group(1))
                cur = None
    return versions


def toml_section_deps(toml_text, section_headers):
    """Extract dependency names + requirements from simple TOML sections.
    Handles `name = "req"`, `name = { ... }` and `name.workspace = true`
    shapes found in this estate's manifests; not a general TOML parser."""
    deps = {}
    in_section = False
    for line in toml_text.splitlines():
        s = line.strip()
        if s.startswith("["):
            in_section = any(s.startswith(h) for h in section_headers)
            continue
        if not in_section or not s or s.startswith("#"):
            continue
        m = re.match(r'^([A-Za-z0-9_-]+)\s*=\s*(.+)$', s)
        if m:
            deps[m.group(1)] = m.group(2).strip()
    return deps


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--task-file")
    ap.add_argument("--task-id")
    ap.add_argument("--repo", required=True)
    ap.add_argument("--crate", help="crate path relative to repo root")
    ap.add_argument("--capability")
    ap.add_argument("--capability-id")
    ap.add_argument("--pain-class")
    ap.add_argument("--out")
    args = ap.parse_args()

    repo = os.path.abspath(os.path.expanduser(args.repo))
    crate_dir = os.path.join(repo, args.crate) if args.crate else repo
    items = {}

    # ---- shared lookups -------------------------------------------------
    registry = load_jsonl(REGISTRY) if os.path.exists(REGISTRY) else []
    registry_sha = sha256_file(REGISTRY) if os.path.exists(REGISTRY) else None
    cap_matches = []
    if registry:
        if args.capability_id:
            cap_matches = [r for r in registry
                           if r.get("id", "").startswith(args.capability_id)]
        elif args.capability:
            q = args.capability.lower()
            exact = [r for r in registry if r.get("name", "").lower() == q]
            sub = [r for r in registry if q in r.get("name", "").lower()]
            cap_matches = exact if exact else sub
    cap_ids = [r["id"] for r in cap_matches]

    rc, top, _ = run(["git", "-C", repo, "rev-parse", "--show-toplevel"])
    toplevel = top.strip() if rc == 0 else None
    rc_h, head, _ = run(["git", "-C", repo, "rev-parse", "HEAD"])
    head = head.strip() if rc_h == 0 else None

    # ---- 1. task ---------------------------------------------------------
    if args.task_file and os.path.exists(args.task_file):
        with open(args.task_file, "rb") as f:
            raw = f.read()
        items["task"] = item(
            {"assignment_path": os.path.abspath(args.task_file),
             "assignment_sha256": sha256_bytes(raw),
             "assignment_text": raw.decode("utf-8", "replace")},
            "RESOLVED", args.task_file, sha256_bytes(raw), "lookup",
            "operator correction or superseding directive", BLOCK,
            "Assignment copied verbatim, never paraphrased (schema item 1).")
    else:
        items["task"] = item(
            None, "UNKNOWN-BLOCK", "task assignment record", None, "lookup",
            "operator correction or superseding directive", BLOCK,
            "No --task-file supplied: the operator's requested outcome is "
            "not on record, so mutation is blocked by the schema's rule.")

    # ---- 2. repo ---------------------------------------------------------
    if toplevel:
        rc_r, remotes, _ = run(["git", "-C", repo, "remote", "-v"])
        remote_set = sorted(set(remotes.split())) if rc_r == 0 else []
        canon_note = None
        if cap_matches:
            paths = [p for r in cap_matches for p in r.get("paths", [])]
            canon_note = ("capability registry record(s) name paths under "
                          "owner '%s'" % cap_matches[0].get("owner"))
            items["repo"] = item(
                {"toplevel": toplevel, "remotes": remote_set,
                 "registry_owner": cap_matches[0].get("owner"),
                 "registry_paths": paths[:8]},
                "RESOLVED", ".git of target + capability registry",
                head, "command", "repo moved/renamed, registry superseded",
                BLOCK, canon_note)
        else:
            items["repo"] = item(
                {"toplevel": toplevel, "remotes": remote_set},
                "RESOLVED", ".git of target", head, "command",
                "repo moved/renamed, registry superseded", BLOCK,
                "No capability matched, so canonical-vs-copy status "
                "against the registry is undetermined.")
    else:
        items["repo"] = item(
            None, "UNKNOWN-BLOCK", ".git of target", None, "command",
            "repo moved/renamed", BLOCK,
            "Target is not inside a git repository (git rev-parse "
            "failed); repository identity cannot be established.")

    # ---- 3. worktree ------------------------------------------------------
    if toplevel:
        rc_b, branch, _ = run(["git", "-C", repo, "branch", "--show-current"])
        branch = branch.strip() if rc_b == 0 else ""
        scope = args.crate if args.crate else "."
        rc_s, porce, err_s = run(
            ["git", "-C", repo, "status", "--porcelain", "--", scope],
            timeout=120)
        if rc_s == 0:
            dirty_lines = [l for l in porce.splitlines() if l]
            dirty_scope = scope
        else:
            dirty_lines, dirty_scope = None, None
        rc_w, wtl, _ = run(["git", "-C", repo, "worktree", "list",
                            "--porcelain"])
        n_worktrees = wtl.count("worktree ") if rc_w == 0 else None
        inv = inventory_lookup(toplevel)
        note = None
        if inv is not None:
            note = ("JANITOR inventory snapshot for this repo: dirty_state="
                    "%s (porcelain count at inventory time), kind=%s. Live "
                    "git wins on disagreement (schema item 3)."
                    % (inv.get("dirty_state"), inv.get("kind")))
            if dirty_lines is not None and isinstance(inv.get("dirty_state"), int) \
                    and inv["dirty_state"] != len(dirty_lines):
                note += (" DISAGREEMENT RECORDED: inventory count %s vs "
                         "live scoped count %s (different scope/time; live "
                         "value is authoritative)."
                         % (inv["dirty_state"], len(dirty_lines)))
        if dirty_lines is None:
            items["worktree"] = item(
                None, "UNKNOWN-BLOCK", "live git state", head, "command",
                "HEAD moves, dirty count changes", BLOCK,
                "git status failed/timed out: %s" % err_s)
        else:
            items["worktree"] = item(
                {"toplevel": toplevel, "branch": branch or "(detached)",
                 "head": head, "dirty_scope": dirty_scope,
                 "dirty_entries": len(dirty_lines),
                 "dirty_sample": dirty_lines[:20],
                 "worktrees": n_worktrees,
                 "inventory_snapshot": inv},
                "RESOLVED", "live git state + janitor-inventory.jsonl",
                head, "command", "HEAD moves, dirty count changes", BLOCK,
                note)
    else:
        items["worktree"] = item(
            None, "UNKNOWN-BLOCK", "live git state", None, "command",
            "HEAD moves, dirty count changes", BLOCK,
            "No git worktree exists for the target.")

    # ---- 4. language+version ----------------------------------------------
    manifest = os.path.join(crate_dir, "Cargo.toml")
    root_manifest = os.path.join(repo, "Cargo.toml")
    edition = rust_req = None
    man_used = None
    for cand in (manifest, root_manifest):
        if os.path.exists(cand):
            txt = open(cand).read()
            m = re.search(r'^\s*edition\s*=\s*"([^"]+)"', txt, re.M)
            if m and edition is None:
                edition, man_used = m.group(1), cand
            m = re.search(r'^\s*rust-version\s*=\s*"([^"]+)"', txt, re.M)
            if m and rust_req is None:
                rust_req = m.group(1)
    tc_file = None
    for cand in (os.path.join(repo, "rust-toolchain.toml"),
                 os.path.join(repo, "rust-toolchain")):
        if os.path.exists(cand):
            tc_file = cand
    rustc_bin = os.path.join(HOME, ".cargo", "bin", "rustc")
    rc_v, ver, _ = run([rustc_bin if os.path.exists(rustc_bin) else "rustc",
                        "--version"])
    rustc_ver = ver.strip() if rc_v == 0 else None
    if edition or rustc_ver:
        items["language_version"] = item(
            {"edition": edition, "rust_version_req": rust_req,
             "toolchain_file": tc_file, "rustc": rustc_ver,
             "manifest_read": man_used},
            "RESOLVED", "repo manifests + rustc --version",
            sha256_file(man_used) if man_used else None, "lookup",
            "manifest or toolchain file changes", BLOCK,
            "Manifest wins over ambient toolchain (schema item 4)." +
            ("" if edition else " No edition key found in manifests read."))
    else:
        items["language_version"] = item(
            None, "UNKNOWN-BLOCK", "repo manifests", None, "lookup",
            "manifest or toolchain file changes", BLOCK,
            "No Cargo manifest with an edition and no rustc available; "
            "language/toolchain cannot be established.")

    # ---- 5. paradigm -------------------------------------------------------
    items["paradigm"] = item(
        None, "UNRESOLVED", "no estate paradigm index exists", None,
        "lookup", "architecture doc revision, major refactor", PROCEED,
        "Missing mechanism: CONTEXT-ENVELOPE item 5 is schema-only and "
        "permits inference; this resolver is deterministic-only and "
        "performs no inference, so the item stays UNRESOLVED rather "
        "than guessed.")

    # ---- 6. architecture ----------------------------------------------------
    crate_desc = None
    if os.path.exists(manifest):
        m = re.search(r'^\s*description\s*=\s*"([^"]+)"',
                      open(manifest).read(), re.M)
        if m:
            crate_desc = m.group(1)
    if cap_matches or crate_desc:
        items["architecture"] = item(
            {"registry_owner": cap_matches[0].get("owner") if cap_matches else None,
             "registry_paths": cap_matches[0].get("paths") if cap_matches else None,
             "crate_description": crate_desc},
            "RESOLVED", "capability registry record + crate manifest",
            cap_matches[0].get("hash") if cap_matches else
            (sha256_file(manifest) if os.path.exists(manifest) else None),
            "lookup", "composition manifest change, registry supersession",
            PROCEED,
            "Layer taken from the registry record's owner/paths and the "
            "crate's own manifest description. Schema item 6 BLOCKs only "
            "for creating a new component/layer at a guessed layer.")
    else:
        items["architecture"] = item(
            None, "UNKNOWN-PROCEED", "capability registry + manifests",
            None, "lookup", "composition manifest change", PROCEED,
            "No registry record and no crate description found.")

    # ---- 7. capability+version ----------------------------------------------
    if cap_matches:
        items["capability"] = item(
            {"matches": [{"id": r["id"], "name": r.get("name"),
                          "owner": r.get("owner"),
                          "ladder": r.get("ladder"),
                          "last_verified": r.get("last_verified"),
                          "record_hash": r.get("hash"),
                          "paths": r.get("paths")} for r in cap_matches]},
            "RESOLVED", REGISTRY, registry_sha, "lookup",
            "registry record hash changes, source at paths changes", BLOCK,
            "Indexed lookup over the 295-record registry (exact name "
            "match preferred over substring).")
    else:
        items["capability"] = item(
            None, "UNKNOWN-BLOCK", REGISTRY, registry_sha, "lookup",
            "registry record hash changes", BLOCK,
            "No registry record matches the requested capability; schema "
            "item 7 BLOCKs building a new implementation before the "
            "registry is exhausted.")

    # ---- 8. interface contract ----------------------------------------------
    if cap_matches:
        r0 = cap_matches[0]
        io_txt = (r0.get("io_in") or "") + (r0.get("io_out") or "")
        if "UNKNOWN" in io_txt.upper() and len(io_txt) < 12:
            st, note = "UNKNOWN-BLOCK", ("Registry record carries UNKNOWN "
                                         "I/O; blast radius unbounded.")
        else:
            st, note = "RESOLVED", ("Registry I/O fields; source remains "
                                    "authoritative where they disagree "
                                    "(schema item 8). IX cross-check not "
                                    "run by this resolver.")
        items["interface_contract"] = item(
            {"callers": r0.get("callers"), "io_in": r0.get("io_in"),
             "io_out": r0.get("io_out"), "symbols": r0.get("symbols")},
            st, "capability registry record " + r0["id"][:16],
            r0.get("hash"), "lookup",
            "interface symbols change, consumer change", BLOCK, note)
    else:
        items["interface_contract"] = item(
            None, "UNRESOLVED", "capability registry record", registry_sha,
            "lookup", "interface symbols change", BLOCK,
            "No capability record matched (see item 7), so there is no "
            "registry interface contract to resolve.")

    # ---- 9. dependencies ------------------------------------------------------
    lockpath = os.path.join(repo, "Cargo.lock")
    if os.path.exists(lockpath) and os.path.exists(manifest):
        versions = parse_lock_versions(lockpath)
        ctxt = open(manifest).read()
        deps = toml_section_deps(ctxt, ["[dependencies]"])
        root_txt = open(root_manifest).read() if os.path.exists(root_manifest) else ""
        ws_deps = toml_section_deps(root_txt, ["[workspace.dependencies]"])
        resolved = []
        for name, req in sorted(deps.items()):
            pinned = versions.get(name)
            entry = {"name": name, "requirement": req,
                     "pinned": pinned[0] if pinned and len(pinned) == 1
                     else pinned}
            if "workspace" in req and name in ws_deps:
                entry["workspace_requirement"] = ws_deps[name]
            resolved.append(entry)
        items["dependencies"] = item(
            {"lockfile": lockpath, "direct_deps": resolved},
            "RESOLVED", "Cargo.lock + crate/workspace manifests",
            sha256_file(lockpath), "lookup", "lockfile hash change", BLOCK,
            "Versions are the lockfile's pinned set, never re-resolved "
            "(schema item 9).")
    else:
        items["dependencies"] = item(
            None, "UNKNOWN-BLOCK", "Cargo.lock + manifests", None, "lookup",
            "lockfile hash change", BLOCK,
            "No Cargo.lock at the repo root or no crate manifest: the "
            "pinned dependency set cannot be established.")

    # ---- 10. domain ------------------------------------------------------------
    items["domain"] = item(
        None, "UNRESOLVED", "no per-task domain-resolution index exists",
        None, "lookup", "manual revision, ontology supersession", PROCEED,
        "Missing mechanism: ontology doctrine (GO-50 / CO-25 / D-25 / "
        "IO-25, SOUL.md s1) exists as prose, not as a queryable per-task "
        "source. PRAXIS graph v1 indexes knowledge but does not yet "
        "resolve a task's domain. Caveat from schema item 10: where the "
        "domain carries regulated/preservation semantics, UNKNOWN "
        "domain rules BLOCK mutation.")

    # ---- 11. environment ---------------------------------------------------------
    rc_u, uname, _ = run(["uname", "-srm"])
    rc_d, dfout, _ = run(["df", "-B1", repo])
    rc_f, fstype, _ = run(["stat", "-f", "-c", "%T", repo])
    mem = {}
    try:
        for line in open("/proc/meminfo"):
            k, v = line.split(":", 1)
            if k in ("MemTotal", "MemAvailable", "SwapTotal", "SwapFree"):
                mem[k] = v.strip()
    except OSError:
        pass
    boot_id = None
    try:
        boot_id = open("/proc/sys/kernel/random/boot_id").read().strip()
    except OSError:
        pass
    df_parts = dfout.splitlines()[-1].split() if rc_d == 0 and dfout else []
    if rc_u == 0 and df_parts:
        items["environment"] = item(
            {"uname": uname.strip(),
             "filesystem": fstype.strip() if rc_f == 0 else None,
             "fs_total_B": int(df_parts[1]), "fs_used_B": int(df_parts[2]),
             "fs_avail_B": int(df_parts[3]), "meminfo": mem,
             "boot_id": boot_id},
            "RESOLVED", "host measurement (uname/df/stat//proc)",
            boot_id, "command", "host/VM replacement, mount change", BLOCK,
            "Measured on the actual target host at resolution time "
            "(schema item 11).")
    else:
        items["environment"] = item(
            None, "UNKNOWN-BLOCK", "host measurement", None, "command",
            "host/VM replacement, mount change", BLOCK,
            "Host measurement commands failed.")

    # ---- 12. applicable standards --------------------------------------------
    std_docs = []
    for path, role in ((SOUL, "constitution (live SOUL.md)"),
                       (os.path.join(HOME, "AGENTS.md"), "estate lessons"),
                       (os.path.join(WS, "praxis-janitor",
                                     "PRAXIS-JANITOR-DIRECTIVE.md"),
                        "PRAXIS x JANITOR directive")):
        if os.path.exists(path):
            std_docs.append({"path": path, "role": role,
                             "sha256": sha256_file(path)})
    if edition or os.path.exists(manifest):
        p = os.path.join(WS, "praxis-janitor", "RUST-69.md")
        if os.path.exists(p):
            std_docs.append({"path": p, "role": "Rust 69 points (SOUL s15)",
                             "sha256": sha256_file(p)})
    if std_docs:
        items["standards"] = item(
            {"documents": std_docs}, "RESOLVED",
            "named document list (schema item 12)",
            sha256_bytes(canon([d["sha256"] for d in std_docs]).encode()),
            "lookup", "any named document's revision change", PROCEED,
            "Lookup over a named document list, never a corpus dump; "
            "absence of a task-specific standard never suspends SOUL.md.")
    else:
        items["standards"] = item(
            None, "UNKNOWN-PROCEED", "named document list", None, "lookup",
            "document revision change", PROCEED,
            "No standing documents found on disk.")

    # ---- 13. known failure modes ----------------------------------------------
    if os.path.exists(TAXONOMY):
        tax = load_jsonl(TAXONOMY)
        matched, residual = [], None
        for t in tax:
            if t.get("class_id") == "AM-99":
                residual = t
                continue
            hit = None
            if args.pain_class and t.get("class_id") == args.pain_class:
                hit = "explicit --pain-class"
            pc = (t.get("prevention_capability") or {}).get("existing") or {}
            if pc.get("capability_id") in cap_ids:
                hit = "prevention capability == resolved capability"
            blob = (t.get("lane_note") or "") + (t.get("acceptance_test") or "")
            crate_name = os.path.basename(crate_dir)
            if crate_name and crate_name in blob:
                hit = "taxonomy lane_note/acceptance_test names this crate"
            if hit:
                matched.append({"class_id": t.get("class_id"),
                                "class_name": t.get("class_name"),
                                "count_unmapped": t.get("count_unmapped"),
                                "verification_status":
                                    t.get("verification_status"),
                                "prevention_fit":
                                    (t.get("prevention_capability") or {})
                                    .get("fit"),
                                "matched_by": hit})
        items["known_failure_modes"] = item(
            {"matched_classes": matched,
             "residual": {"class_id": "AM-99",
                          "count_unmapped":
                              residual.get("count_unmapped") if residual else None,
                          "meaning": "no named class fits; explicit residual"}},
            "RESOLVED", TAXONOMY, sha256_file(TAXONOMY), "lookup",
            "taxonomy revision, new classified Pain records", PROCEED,
            "A class is closed only by demonstrated enforcement on the "
            "execution path (directive s7); verification_status is the "
            "taxonomy row's own value, not this resolver's claim.")
    else:
        items["known_failure_modes"] = item(
            None, "UNRESOLVED", TAXONOMY, None, "lookup",
            "taxonomy revision", PROCEED,
            "Pain taxonomy file absent at the schema's named path.")

    # ---- 14. verification requirements -------------------------------------------
    reg_tests = []
    for r in cap_matches:
        reg_tests += r.get("tests") or []
    test_files = []
    tdir = os.path.join(crate_dir, "tests")
    if os.path.isdir(tdir):
        test_files = sorted(os.listdir(tdir))[:50]
    if reg_tests or test_files:
        items["verification"] = item(
            {"registry_tests": reg_tests, "test_files": test_files,
             "ladder": "SOUL.md s7 evidence states; required grade comes "
                       "from the task's risk class, never a fixed count"},
            "RESOLVED", "registry record tests field + repo test tree",
            cap_matches[0].get("hash") if cap_matches else None, "lookup",
            "test tree change, registry record change", BLOCK,
            "BLOCK applies to promotion/claiming completion, not to "
            "doing the work (schema item 14).")
    else:
        items["verification"] = item(
            None, "UNKNOWN-BLOCK", "registry record tests + repo test tree",
            None, "lookup", "test tree change", BLOCK,
            "No tests found in the registry record or the crate test "
            "tree: no acceptance battery is known, so no grade may be "
            "claimed for this task.")

    # ---- 15. resource constraints --------------------------------------------------
    latest_series = None
    if os.path.exists(SERIES):
        with open(SERIES) as f:
            lines = [l for l in f if l.strip()]
        if lines:
            latest_series = json.loads(lines[-1])
    env_val = items["environment"]["value"] or {}
    items["resource_constraints"] = item(
        {"headroom_measured_now": {"fs_avail_B": env_val.get("fs_avail_B"),
                                   "mem_available": env_val.get("meminfo", {})
                                   .get("MemAvailable")},
         "series_latest_sample": latest_series,
         "predicted_demand": None},
        "UNKNOWN-BLOCK", "RESOURCE-BASELINE.md + resource-series.jsonl + "
        "live df", env_val.get("boot_id"), "command",
        "every new series sample", BLOCK,
        "Headroom is measured, but predicted demand for this task is "
        "UNKNOWN: no per-workload measured-run index exists. Directive "
        "s9: unknown demand admits only a bounded measurement run, "
        "never unrestricted execution. No fixed thresholds are used.")

    # ---- 16. authority limits ---------------------------------------------------------
    reserved, soul_sha = [], None
    if os.path.exists(SOUL):
        soul_sha = sha256_file(SOUL)
        txt = open(SOUL).read()
        m = re.search(r"Explicit authorization remains mandatory for:\s*\n"
                      r"(.+?)\nAuthorization may be", txt, re.S)
        if m:
            seg = m.group(1)
            reserved = [l.strip() for l in seg.splitlines()
                        if l.strip().endswith(".") and
                        not l.strip().startswith(("Muse", "Never"))]
            if not reserved:  # bullet-list rendering fallback
                reserved = [l.strip("- ").strip() for l in seg.splitlines()
                            if l.strip().startswith("- ")]
    if reserved:
        items["authority_limits"] = item(
            {"reserved_actions_requiring_explicit_authorization": reserved,
             "rule": "the narrower of standing rules (SOUL.md) and the "
                     "task assignment wins; authority is never inferred "
                     "from capability"},
            "RESOLVED", SOUL, soul_sha, "lookup",
            "operator instruction, assignment change", BLOCK,
            "Reserved-action list extracted by bounded section read of "
            "the live SOUL.md (s2.4).")
    else:
        items["authority_limits"] = item(
            None, "UNRESOLVED", SOUL, soul_sha, "lookup",
            "operator instruction", BLOCK,
            "Could not extract the reserved-actions section from "
            "SOUL.md; the mechanism (bounded section extraction) needs "
            "adjustment to the current SOUL revision's headings.")

    # ---- 17. preservation requirements --------------------------------------------------
    inv_top = inventory_lookup(toplevel) if toplevel else None
    inv_crate = inventory_lookup(crate_dir) if crate_dir != repo else inv_top
    if inv_top:
        items["preservation"] = item(
            {"repo_record": inv_top, "crate_record": inv_crate,
             "default_rule": "unknown provenance => preservation REQUIRED "
                             "(directive s12); disk pressure is never "
                             "deletion authority"},
            "RESOLVED", INVENTORY, sha256_file(INVENTORY), "lookup",
            "inventory refresh, dirty-state change", BLOCK,
            "Preservation class read from the JANITOR inventory; live "
            "dirty state is item 3.")
    else:
        items["preservation"] = item(
            None, "UNKNOWN-BLOCK", INVENTORY, None, "lookup",
            "inventory refresh", BLOCK,
            "Target repo has no JANITOR inventory record: preservation "
            "class unknown, so destructive/overwriting steps BLOCK "
            "(schema item 17).")

    # ---- 18. external-resource policy ------------------------------------------------------
    if os.path.exists(EXTRES):
        rows = []
        for line in open(EXTRES):
            if line.startswith("| **"):
                cells = [c.strip() for c in line.strip().strip("|").split("|")]
                name = cells[0].strip("*").strip()
                status = ("VERIFIED" if "**VERIFIED**" in line else
                          "UNKNOWN" if "UNKNOWN" in line else "OTHER")
                rows.append({"resource": name, "ladder_status": status,
                             "evidence_cell": cells[2][:160] if len(cells) > 2
                             else ""})
        verified = [r["resource"] for r in rows
                    if r["ladder_status"] == "VERIFIED"]
        items["external_resources"] = item(
            {"resources": rows, "verified_by_invocation": verified,
             "policy": "a resource is usable only at VERIFIED status for "
                       "the workload class; secrets, operator data, "
                       "ledger/memory and unpublished source never leave "
                       "(EXTERNAL-RESOURCES.md confidentiality screen)"},
            "RESOLVED", EXTRES, sha256_file(EXTRES), "lookup",
            "any failed invocation, quota/ladder re-test, policy change",
            BLOCK,
            "Statuses are the 2026-12-01 report's own dated claims; "
            "VERIFIED decays and is re-earned by invocation (directive "
            "s2). This resolver did not re-invoke any resource.")
    else:
        items["external_resources"] = item(
            None, "UNKNOWN-BLOCK", EXTRES, None, "lookup",
            "policy change", BLOCK,
            "EXTERNAL-RESOURCES.md absent: no resource may be treated "
            "as verified.")

    # ---- 19. escalation conditions (mechanical over items 1-18) -------------------------
    triggers = []
    for k, v in items.items():
        if v["status"] == "UNKNOWN-BLOCK":
            triggers.append("BLOCK-unknown item present: %s" % k)
        if v["status"] == "UNRESOLVED" and v["on_unknown"] == BLOCK:
            triggers.append("UNRESOLVED BLOCK-policy item: %s" % k)
    wt = items.get("worktree", {}).get("note") or ""
    if "DISAGREEMENT RECORDED" in wt:
        triggers.append("worktree: inventory snapshot disagrees with "
                        "live git state")
    items["escalation_conditions"] = item(
        {"standing_triggers": ["material contradiction between resolved "
                               "items (never silently resolved)",
                               "authority boundary (item 16)",
                               "preservation conflict (item 17)",
                               "resource admission failure (item 15)",
                               "verification impossibility (item 14)"],
         "triggers_detected_now": triggers},
        "RESOLVED", "mechanical comparison over items 1-18", None,
        "mechanical", "directive/SOUL revision", PROCEED,
        "Detection is a deterministic comparison (schema item 19); a "
        "detected trigger with unknown severity escalates.")

    # ---- 20. unknowns (mechanical aggregation) --------------------------------------------
    unknowns = [{"item": k, "status": v["status"],
                 "on_unknown": v["on_unknown"],
                 "reason": v.get("note")} for k, v in items.items()
                if v["status"] != "RESOLVED"]
    items["unknowns"] = item(
        {"unknown_set": unknowns}, "RESOLVED",
        "the envelope itself (derived)", None, "mechanical",
        "any item's status change", PROCEED,
        "Derived set, recomputed at resolution; never edited directly.")

    valid = not any(v["on_unknown"] == BLOCK and v["status"] != "RESOLVED"
                    for v in items.values())
    resolved_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    task_id = args.task_id or (os.path.basename(args.task_file)
                               if args.task_file else "unspecified")
    env_id = sha256_bytes(canon({"task_id": task_id, "repo_path": repo,
                                 "head_rev": head,
                                 "resolved_at": resolved_at}).encode())
    envelope = {"envelope_id": env_id, "task_id": task_id,
                "resolved_at": resolved_at, "resolver": RESOLVER_ID,
                "target": {"repo": repo, "crate": args.crate,
                           "capability_query": args.capability,
                           "capability_id_query": args.capability_id,
                           "pain_class": args.pain_class},
                "items": items, "valid": valid}
    out = json.dumps(envelope, indent=1)
    if args.out:
        with open(args.out, "w") as f:
            f.write(out + "\n")
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
