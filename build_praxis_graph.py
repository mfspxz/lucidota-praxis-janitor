#!/usr/bin/env python3
"""PRAXIS graph v1 builder.

Builds the engineering-knowledge graph over the six substrates
(Pain / Manuals / Capabilities / Praxis / Context / Empirical Memory)
deterministically from source artifacts on disk. No LLM calls, no
inference: every edge cites the artifact that evidences it. Node and
edge ids are sha256 of canonical JSON (estate rule: never Python
hash()). Rerunnable: same inputs -> same ids.

Outputs (in this directory):
  praxis-graph.sqlite       canonical store (schema below)
  praxis-graph-nodes.jsonl  export
  praxis-graph-edges.jsonl  export
  praxis-graph-build.json   build manifest: source revisions + counts

SQLite schema:
  nodes(id TEXT PRIMARY KEY, type TEXT, substrate TEXT, name TEXT,
        props TEXT /*json*/, source_path TEXT, source_revision TEXT)
  edges(id TEXT PRIMARY KEY, src TEXT, dst TEXT, type TEXT,
        evidence_source TEXT, evidence_detail TEXT)
  indexes on nodes(type), nodes(substrate), edges(src), edges(dst),
  edges(type).
"""
import hashlib, json, os, re, sqlite3, sys
from datetime import datetime, timezone

HOME = os.path.expanduser("~")
WS = os.path.join(HOME, "workspace")
PJ = os.path.join(WS, "praxis-janitor")
REGISTRY = os.path.join(WS, "capability-registry", "registry.jsonl")
TAXONOMY = os.path.join(WS, "sun-eater", "pain-taxonomy.jsonl")
INTEGRATION = os.path.join(WS, "sun-eater", "integration")
CONSTRAINTS = os.path.join(WS, "manualforge", "manuals",
                           "composed-organism", "compiled",
                           "constraints.json")
COMPILE_REPORT = os.path.join(WS, "manualforge", "manuals",
                              "composed-organism", "compiled",
                              "compile-report.json")
MANUAL = os.path.join(WS, "manualforge", "manuals", "composed-organism",
                      "MANUAL.md")
RUST69 = os.path.join(PJ, "RUST-69.md")
PATTERN = os.path.join(PJ, "PATTERN-BACKOFFICE.md")
CTXENV = os.path.join(PJ, "CONTEXT-ENVELOPE.md")
EXTRES = os.path.join(PJ, "EXTERNAL-RESOURCES.md")
DIRECTIVE = os.path.join(PJ, "PRAXIS-JANITOR-DIRECTIVE.md")
SOUL = os.path.join(HOME, "SOUL.md")
RECEIPTS_INDEX = os.path.join(WS, "sun-eater", "receipts-index.jsonl")
GRADES_INDEX = os.path.join(WS, "sun-eater", "grades-index.jsonl")
INVENTORY = os.path.join(PJ, "janitor-inventory.jsonl")
SERIES = os.path.join(PJ, "resource-series.jsonl")
LEDGER_DIR = os.path.join(HOME, "ledger")
ENVELOPES = [os.path.join(PJ, "examples",
                          "envelope-a-worklease-cancel-seam.json"),
             os.path.join(PJ, "examples", "envelope-b-manual-policy.json")]

SUBSTRATES = ["Pain", "Manuals", "Capabilities", "Praxis", "Context",
              "Empirical Memory"]

nodes, edges = {}, {}


def canon(o):
    return json.dumps(o, sort_keys=True, separators=(",", ":"))


def nid(ntype, key):
    return hashlib.sha256(canon({"type": ntype, "key": key})
                          .encode()).hexdigest()


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def add_node(ntype, key, substrate, name, props, source_path,
             source_revision):
    i = nid(ntype, key)
    nodes[i] = {"id": i, "type": ntype, "substrate": substrate,
                "name": name, "props": props, "source_path": source_path,
                "source_revision": source_revision}
    return i


def add_edge(src, dst, etype, evidence_source, evidence_detail):
    i = hashlib.sha256(canon({"src": src, "dst": dst, "type": etype})
                       .encode()).hexdigest()
    edges[i] = {"id": i, "src": src, "dst": dst, "type": etype,
                "evidence_source": evidence_source,
                "evidence_detail": evidence_detail}
    return i


def load_jsonl(path):
    with open(path) as f:
        return [json.loads(l) for l in f if l.strip()]


def main():
    src_rev = {}
    for p in (REGISTRY, TAXONOMY, CONSTRAINTS, COMPILE_REPORT, MANUAL,
              RUST69, PATTERN, CTXENV, EXTRES, DIRECTIVE, SOUL,
              RECEIPTS_INDEX, GRADES_INDEX, INVENTORY, SERIES):
        src_rev[p] = sha256_file(p) if os.path.exists(p) else None

    sub_ids = {s: add_node("substrate", s, s, s, {}, None, None)
               for s in SUBSTRATES}

    # ---- Capabilities substrate: the 295-record registry ----------------
    registry = load_jsonl(REGISTRY)
    cap_by_registry_id, cap_by_name = {}, {}
    for r in registry:
        i = add_node("capability", r["id"], "Capabilities", r.get("name"),
                     {"registry_id": r["id"], "owner": r.get("owner"),
                      "ladder": r.get("ladder"),
                      "last_verified": r.get("last_verified"),
                      "paths": r.get("paths"),
                      "symbols": r.get("symbols"),
                      "source": r.get("source")},
                     REGISTRY, r.get("hash"))
        cap_by_registry_id[r["id"]] = i
        cap_by_name[(r.get("name") or "").lower()] = i

    def find_cap(substr):
        q = substr.lower()
        for name, i in cap_by_name.items():
            if q in name:
                return i
        return None

    lease_queue_cap = find_cap("lease queue — cas claim")
    worklease_cap = find_cap("durable work leases")
    dispatcher_cap = find_cap("production dispatcher (only production-path")
    manual_policy_cap = find_cap("executable manual policy")

    # ---- Pain substrate: taxonomy classes --------------------------------
    taxonomy = load_jsonl(TAXONOMY)
    pain_ids = {}
    for t in taxonomy:
        i = add_node("pain_class", t["class_id"], "Pain",
                     "%s %s" % (t["class_id"], t.get("class_name")),
                     {"class_id": t["class_id"],
                      "class_name": t.get("class_name"),
                      "count_unmapped": t.get("count_unmapped"),
                      "failure": t.get("failure"),
                      "causal_mechanism": t.get("causal_mechanism"),
                      "verification_status": t.get("verification_status"),
                      "acceptance_test": t.get("acceptance_test")},
                     TAXONOMY, src_rev[TAXONOMY])
        pain_ids[t["class_id"]] = i

    # evidence nodes for integration receipt/report files
    evidence_file_ids = {}
    if os.path.isdir(INTEGRATION):
        for fn in sorted(os.listdir(INTEGRATION)):
            if fn.endswith(".md") and ("RECEIPT" in fn or "receipt" in fn
                                       or "report" in fn or "REPORT" in fn
                                       or fn.startswith("DOGFOOD")):
                p = os.path.join(INTEGRATION, fn)
                evidence_file_ids[p] = add_node(
                    "evidence", p, "Empirical Memory", fn,
                    {"path": p}, p, sha256_file(p))

    for t in taxonomy:
        pc = t.get("prevention_capability") or {}
        ex = pc.get("existing") or {}
        if ex.get("capability_id") in cap_by_registry_id:
            add_edge(pain_ids[t["class_id"]],
                     cap_by_registry_id[ex["capability_id"]],
                     "prevented_by", TAXONOMY,
                     "prevention_capability.existing for %s (fit=%s)"
                     % (t["class_id"], pc.get("fit")))
        vr = t.get("verification_receipt")
        if vr and vr in evidence_file_ids:
            add_edge(pain_ids[t["class_id"]], evidence_file_ids[vr],
                     "verified_by", TAXONOMY,
                     "verification_receipt field of %s (status %s)"
                     % (t["class_id"], t.get("verification_status")))

    # ---- Manuals substrate: manual, clauses, compiled constraints --------
    crep = json.load(open(COMPILE_REPORT))
    digest = crep.get("clause_set_digest")
    manual_id = add_node("manual", MANUAL, "Manuals",
                         "composed-organism MANUAL.md",
                         {"path": MANUAL, "clause_set_digest": digest,
                          "compiled_constraints":
                              crep.get("compiled_constraints"),
                          "clauses": crep.get("clauses"),
                          "uncompiled": crep.get("uncompiled")},
                         MANUAL, sha256_file(MANUAL))
    cons = json.load(open(CONSTRAINTS))
    constraint_entries = []
    for entry in cons.get("log", []):
        for op in entry:
            if op.get("op") == "add" and isinstance(op.get("value"), dict):
                constraint_entries.append(op["value"])
    for c in constraint_entries:
        src = c.get("source") or {}
        clause_key = "s%s:L%s:%s" % (src.get("section"), src.get("line"),
                                     src.get("span"))
        clause_id = add_node(
            "manual_clause", clause_key, "Manuals",
            "MANUAL s%s: %s" % (src.get("section"), src.get("span")),
            {"section": src.get("section"), "line": src.get("line"),
             "span": src.get("span"), "type": src.get("type"),
             "issuer": src.get("issuer"), "scope": src.get("scope")},
            MANUAL, sha256_file(MANUAL))
        cons_id = add_node(
            "constraint", c["id"], "Manuals",
            "%s %s `%s`" % (c["id"], c.get("kind"), c.get("target")),
            {"constraint_id": c["id"], "kind": c.get("kind"),
             "target": c.get("target"), "predicate": c.get("predicate"),
             "clause_set_digest": digest},
            CONSTRAINTS, src_rev[CONSTRAINTS])
        add_edge(clause_id, cons_id, "compiles_to", CONSTRAINTS,
                 "constraints.json log entry %s carries source section/"
                 "line/span of the manual clause" % c["id"])
        add_edge(clause_id, manual_id, "clause_of", CONSTRAINTS,
                 "clause source is MANUAL.md s%s line %s"
                 % (src.get("section"), src.get("line")))
        if manual_policy_cap:
            add_edge(cons_id, manual_policy_cap, "enforced_by", REGISTRY,
                     "registry record 'Executable manual policy' paths "
                     "include the compiled artifacts and dispatcher "
                     "evaluate_policy call sites; P1B receipt wires "
                     "predicate evaluation into the production path")
    mf_cap = find_cap("manual forge") or find_cap("manualforge")
    p1_receipt = os.path.join(INTEGRATION, "P1-MANUAL-POLICY-RECEIPT.md")
    if mf_cap:
        add_edge(manual_id, mf_cap, "compiled_by", REGISTRY,
                 "registry record for the Manual Forge compiler")
    elif p1_receipt in evidence_file_ids:
        add_edge(manual_id, evidence_file_ids[p1_receipt], "compiled_by",
                 p1_receipt,
                 "compiler is manualforge `mf`; no registry record for "
                 "the compiler was found by name lookup (named gap)")

    # ---- Praxis substrate: standards, rules, patterns ----------------------
    soul_id = add_node("standard_doc", SOUL, "Praxis",
                       "SOUL.md (constitution, rev 2.0)",
                       {"path": SOUL, "role": "constitution"},
                       SOUL, src_rev[SOUL])
    r69_id = add_node("standard_doc", RUST69, "Praxis",
                      "THE 69 POINTS — Rust Development, Perfected",
                      {"path": RUST69, "role": "engineering standard",
                       "incorporated_as": "SOUL.md s15"},
                      RUST69, src_rev[RUST69])
    add_edge(r69_id, soul_id, "incorporated_into", RUST69,
             "RUST-69.md header / MEMORY record: the 69 points are "
             "SOUL.md s15")
    lines69 = open(RUST69).read().splitlines()
    section = None
    starts = []  # (line_idx, point_number, title)
    for idx, line in enumerate(lines69):
        hm = re.match(r"^## (.+)$", line)
        if hm:
            section = hm.group(1)
        pm = re.match(r"^(\d+)\.\s+\*\*(.+?)\*\*", line)
        if not pm and re.match(r"^\d+\.\s+\*\*", line):
            # bold title wraps across lines: join until the closing **
            joined = line
            j = idx
            while joined.count("**") < 2 and j + 1 < len(lines69):
                j += 1
                joined += " " + lines69[j].strip()
            pm = re.match(r"^(\d+)\.\s+\*\*(.+?)\*\*", joined)
        if pm:
            starts.append((idx, int(pm.group(1)),
                           re.sub(r"\s+", " ", pm.group(2))
                           .rstrip(".,;:").strip(), section))
    n_rules = 0
    for j, (idx, num, title, sec) in enumerate(starts):
        end = starts[j + 1][0] if j + 1 < len(starts) else len(lines69)
        block = "\n".join(lines69[idx:end])
        enf = None
        em = re.search(r"\(Enforcement: ([^)]+)\)", block)
        jm = re.search(r"\((JUDGMENT[^)]*)\)", block)
        if em:
            enf = "Enforcement: " + em.group(1)
        elif jm:
            enf = jm.group(1)
        rid = add_node("rule", "R69-%d" % num, "Praxis",
                       "69-points #%d: %s" % (num, title),
                       {"point": num, "section": sec, "title": title,
                        "enforcement": enf}, RUST69, src_rev[RUST69])
        add_edge(rid, r69_id, "contained_in", RUST69,
                 "numbered point %d in RUST-69.md" % num)
        n_rules += 1

    pattern_id = add_node("pattern", PATTERN, "Praxis",
                          "Backoffice (Fossil-harvested pattern)",
                          {"path": PATTERN,
                           "status": "harvested, not yet implemented",
                           "shape": "short-lived background processes "
                                    "spawned by foreground activity; "
                                    "lease record inside the maintained "
                                    "store; next-holder pre-registration"},
                          PATTERN, src_rev[PATTERN])
    if lease_queue_cap:
        add_edge(pattern_id, lease_queue_cap, "shares_primitive_with",
                 PATTERN,
                 "PATTERN-BACKOFFICE.md: 'The lease shape is the same "
                 "primitive as ref-lease-queue'")
    if worklease_cap and lease_queue_cap:
        add_edge(worklease_cap, lease_queue_cap, "composes", REGISTRY,
                 "worklease registry record paths: 'ref-lease-queue "
                 "(consumed unmodified: LeaseQueue<SqliteStore, "
                 "SystemClock>)'")

    # dispatcher crate dependencies -> capability records (Cargo.toml path
    # deps of guardwire-graph, matched to registry records by path text)
    gw_manifest = os.path.join(WS, "organelles", "crates",
                               "guardwire-graph", "Cargo.toml")
    dep_notes = []
    if dispatcher_cap and os.path.exists(gw_manifest):
        gtxt = open(gw_manifest).read()
        man_dir = os.path.dirname(gw_manifest)
        for dep in sorted(set(re.findall(
                r'path\s*=\s*"([^"]+)"', gtxt))):
            resolved = os.path.normpath(os.path.join(man_dir, dep))
            segs = [s for s in resolved.split(os.sep) if s]
            tail2 = "/".join(segs[-2:])
            crate = segs[-1]
            # primary: record whose FIRST path contains the resolved tail
            hits = [r for r in registry
                    if r.get("paths") and tail2 in r["paths"][0]]
            basis = "first-path contains resolved dep tail '%s'" % tail2
            if not hits and crate not in ("rs", "src", "crates"):
                seg_hits = [r for r in registry
                            if any(crate in (p or "").split("/")
                                   for p in r.get("paths", []))]
                if len(seg_hits) == 1:
                    hits = seg_hits
                    basis = ("unique path-segment match on crate dir "
                             "'%s'" % crate)
            if not hits:
                dep_notes.append("dep '%s' (tail '%s'): no unambiguous "
                                 "registry match - no edge emitted"
                                 % (dep, tail2))
                continue
            for r in hits:
                if cap_by_registry_id[r["id"]] != dispatcher_cap:
                    add_edge(dispatcher_cap, cap_by_registry_id[r["id"]],
                             "depends_on", gw_manifest,
                             "guardwire-graph Cargo.toml path dep '%s'; "
                             "match basis: %s" % (dep, basis))

    # ---- Context substrate: envelope schema, items, directive, resources ---
    dir_id = add_node("context_doc", DIRECTIVE, "Context",
                      "PRAXIS x JANITOR directive",
                      {"path": DIRECTIVE}, DIRECTIVE, src_rev[DIRECTIVE])
    ctx_id = add_node("context_doc", CTXENV, "Context",
                      "CONTEXT-ENVELOPE.md (schema v1)",
                      {"path": CTXENV}, CTXENV, src_rev[CTXENV])
    add_edge(ctx_id, dir_id, "derived_from", CTXENV,
             "CONTEXT-ENVELOPE.md header: schema for directive s4/s5")
    ctxt = open(CTXENV).read()
    parts = re.split(r"\n### (\d+)\.\s+", ctxt)
    # parts: [pre, num, body, num, body, ...]
    for i in range(1, len(parts) - 1, 2):
        num, body = parts[i], parts[i + 1]
        title = body.split("\n", 1)[0].strip()
        key = re.split(r"\s+—", title)[0].strip()
        grounded = "GROUNDED" in title
        ou = re.search(r"On UNKNOWN:\*\*\s*\*\*(BLOCK|PROCEED)", body)
        primary = ou.group(1) if ou else None
        mixed = bool(re.search(r"On UNKNOWN", body)) and \
            ("**BLOCK**" in body and "PROCEED" in body)
        iid = add_node("context_item", key, "Context",
                       "envelope item %s: %s" % (num, key),
                       {"item_number": int(num), "key": key,
                        "grounded_in_schema_doc": grounded,
                        "on_unknown_primary": primary,
                        "on_unknown_mixed": mixed},
                       CTXENV, src_rev[CTXENV])
        add_edge(iid, ctx_id, "defined_in", CTXENV,
                 "CONTEXT-ENVELOPE.md item %s" % num)

    ext_id = add_node("context_doc", EXTRES, "Context",
                      "EXTERNAL-RESOURCES.md (s2 verification report)",
                      {"path": EXTRES}, EXTRES, src_rev[EXTRES])
    n_res = 0
    for line in open(EXTRES):
        if line.startswith("| **"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            name = cells[0].strip("*").strip()
            status = ("VERIFIED" if "**VERIFIED**" in line else
                      "UNKNOWN" if "UNKNOWN" in line else "OTHER")
            rid = add_node("external_resource", name, "Context", name,
                           {"ladder_status_from_report": status,
                            "route": cells[1] if len(cells) > 1 else None,
                            "report_date": "2026-12-01"},
                           EXTRES, src_rev[EXTRES])
            add_edge(rid, ext_id, "documented_in", EXTRES,
                     "per-resource results table row")
            n_res += 1

    # JANITOR inventory summary (Context: estate state index)
    inv_counts = {"records": 0, "git_repos": 0, "dirty_repos": 0,
                  "preservation": {}}
    with open(INVENTORY) as f:
        for line in f:
            r = json.loads(line)
            inv_counts["records"] += 1
            if r.get("is_git"):
                inv_counts["git_repos"] += 1
                if isinstance(r.get("dirty_state"), int) \
                        and r["dirty_state"] > 0:
                    inv_counts["dirty_repos"] += 1
            p = r.get("preservation")
            inv_counts["preservation"][p] = \
                inv_counts["preservation"].get(p, 0) + 1
    inv_id = add_node("context_store", INVENTORY, "Context",
                      "JANITOR inventory v1 (summary)",
                      inv_counts, INVENTORY, src_rev[INVENTORY])

    # worked-example envelopes
    for ep in ENVELOPES:
        if not os.path.exists(ep):
            continue
        env = json.load(open(ep))
        eid = add_node("envelope", env["envelope_id"], "Context",
                       "envelope %s (%s)" % (env["envelope_id"][:12],
                                             env.get("task_id")),
                       {"envelope_id": env["envelope_id"],
                        "task_id": env.get("task_id"),
                        "resolved_at": env.get("resolved_at"),
                        "valid": env.get("valid"),
                        "target": env.get("target")}, ep, sha256_file(ep))
        for m in (env["items"].get("capability", {}).get("value")
                  or {}).get("matches", []):
            if m["id"] in cap_by_registry_id:
                add_edge(eid, cap_by_registry_id[m["id"]], "resolves",
                         ep, "envelope item 7 matched this registry "
                             "record by indexed lookup")

    # ---- Empirical Memory substrate ---------------------------------------
    ri = load_jsonl(RECEIPTS_INDEX)
    for e in ri:
        key = "%s|%s" % (e.get("id"), e.get("receipt"))
        eid = add_node("evidence_entry", key, "Empirical Memory",
                       "receipts-index: %s" % (e.get("receipt")),
                       {"register": e.get("register"),
                        "receipt": e.get("receipt"),
                        "proof": e.get("proof"), "anchor": e.get("anchor")},
                       RECEIPTS_INDEX, src_rev[RECEIPTS_INDEX])
        if e.get("id") in cap_by_registry_id:
            add_edge(eid, cap_by_registry_id[e["id"]], "supports",
                     RECEIPTS_INDEX,
                     "receipts-index id equals the registry record id")
    gi = load_jsonl(GRADES_INDEX)
    for g in gi:
        add_node("assurance_grade", g.get("id"), "Empirical Memory",
                 "assurance grade %s" % (g.get("id"))[:40],
                 {"grade": g.get("grade"), "evidence": g.get("evidence"),
                  "basis": g.get("basis"), "source": g.get("source")},
                 GRADES_INDEX, src_rev[GRADES_INDEX])
    ledger_files = [f for f in sorted(os.listdir(LEDGER_DIR))
                    if f.startswith("ledger-") and f.endswith(".jsonl")]
    total_lines = 0
    for fn in ledger_files:
        with open(os.path.join(LEDGER_DIR, fn)) as f:
            total_lines += sum(1 for _ in f)
    add_node("empirical_store", LEDGER_DIR, "Empirical Memory",
             "estate Proof Ledger (~/ledger)",
             {"files": ledger_files, "total_records": total_lines},
             LEDGER_DIR, None)
    series = load_jsonl(SERIES)
    add_node("empirical_series", SERIES, "Empirical Memory",
             "JANITOR resource time series",
             {"samples": len(series),
              "latest_ts": series[-1].get("ts_utc") if series else None},
             SERIES, src_rev[SERIES])

    # ---- membership edges ---------------------------------------------------
    for i, n in list(nodes.items()):
        if n["type"] != "substrate":
            add_edge(i, sub_ids[n["substrate"]], "part_of", "graph schema",
                     "substrate membership")

    # ---- write outputs --------------------------------------------------------
    db = os.path.join(PJ, "praxis-graph.sqlite")
    if os.path.exists(db):
        os.remove(db)
    con = sqlite3.connect(db)
    con.executescript(
        "CREATE TABLE nodes(id TEXT PRIMARY KEY, type TEXT, substrate "
        "TEXT, name TEXT, props TEXT, source_path TEXT, "
        "source_revision TEXT);"
        "CREATE TABLE edges(id TEXT PRIMARY KEY, src TEXT, dst TEXT, "
        "type TEXT, evidence_source TEXT, evidence_detail TEXT);"
        "CREATE INDEX idx_nodes_type ON nodes(type);"
        "CREATE INDEX idx_nodes_substrate ON nodes(substrate);"
        "CREATE INDEX idx_edges_src ON edges(src);"
        "CREATE INDEX idx_edges_dst ON edges(dst);"
        "CREATE INDEX idx_edges_type ON edges(type);")
    con.executemany(
        "INSERT INTO nodes VALUES (?,?,?,?,?,?,?)",
        [(n["id"], n["type"], n["substrate"], n["name"],
          canon(n["props"]), n["source_path"], n["source_revision"])
         for n in nodes.values()])
    con.executemany(
        "INSERT INTO edges VALUES (?,?,?,?,?,?)",
        [(e["id"], e["src"], e["dst"], e["type"], e["evidence_source"],
          e["evidence_detail"]) for e in edges.values()])
    con.commit()
    con.close()
    with open(os.path.join(PJ, "praxis-graph-nodes.jsonl"), "w") as f:
        for n in sorted(nodes.values(), key=lambda x: x["id"]):
            f.write(canon(n) + "\n")
    with open(os.path.join(PJ, "praxis-graph-edges.jsonl"), "w") as f:
        for e in sorted(edges.values(), key=lambda x: x["id"]):
            f.write(canon(e) + "\n")

    from collections import Counter
    manifest = {
        "built_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "builder": "build_praxis_graph.py/1.0",
        "source_revisions": src_rev,
        "nodes_total": len(nodes), "edges_total": len(edges),
        "nodes_by_type": dict(Counter(n["type"] for n in nodes.values())),
        "nodes_by_substrate": dict(Counter(n["substrate"]
                                           for n in nodes.values())),
        "edges_by_type": dict(Counter(e["type"] for e in edges.values())),
        "dependency_match_notes": dep_notes,
        "rust69_rules_parsed": n_rules,
        "external_resources_parsed": n_res,
        "constraints_parsed": len(constraint_entries),
    }
    with open(os.path.join(PJ, "praxis-graph-build.json"), "w") as f:
        json.dump(manifest, f, indent=1)
    print(json.dumps(manifest, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
