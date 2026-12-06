#!/usr/bin/env python3
"""Integration point 4 (Lane H3b): the CI grep gate, as an audit.

Scans estate sources for raw deletion calls outside the
preservation-gate crate and the shim layer. Detective, not
preventive: it names every call site so a reviewer can migrate it to
the gate. A raw call found here is a defect of the same class as an
N+1 query (PRESERVATION-INVARIANT.md section 4, layer 2).

Implementation: ripgrep does the enumeration and matching (native,
indexed-speed). The first cut of this audit walked the tree in
Python and took >19 minutes without finishing; that path is retired
— computation through deterministic machinery, per estate law.

Scope: the given root, *.{rs,py,sh}; ripgrep's default ignore rules
exclude .git and target/ (build output is not source). Additionally
excluded by path: the preservation-gate crate itself, gate-guard.sh,
the rm shim, and this script.

Usage: audit-raw-deletion.py [root] [out.json]
"""
import json
import os
import subprocess
import sys

PATTERNS = {
    "rust": r"remove_file|remove_dir_all|fs::remove|std::fs::remove",
    "python": r"os\.remove|os\.unlink|os\.rmdir|shutil\.rmtree|Path\([^)]*\)\.unlink",
    "shell": r"(^|[^A-Za-z0-9_/.-])rm[[:space:]]+-[a-zA-Z]*[rf]",
}
GLOBS = {"rust": "*.rs", "python": "*.py", "shell": "*.sh"}


def is_excluded(path):
    if "preservation-gate" in path:
        return True
    if path.endswith(("gate-guard.sh", os.sep + "bin" + os.sep + "rm")):
        return True
    return False


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/workspace")
    out_path = sys.argv[2] if len(sys.argv) > 2 else None
    hits = []
    for kind, pattern in PATTERNS.items():
        r = subprocess.run(
            ["rg", "-n", "--no-heading", "--with-filename",
             "-g", GLOBS[kind], "-e", pattern, root],
            capture_output=True, text=True, timeout=600)
        # rg exit 1 = no matches; 0 = matches; >1 = error
        if r.returncode not in (0, 1):
            print(f"rg failed for {kind}: {r.stderr[:400]}",
                  file=sys.stderr)
            return 3
        for line in r.stdout.splitlines():
            path, _, rest = line.partition(":")
            lineno, _, text = rest.partition(":")
            rel = os.path.relpath(path, root)
            if is_excluded(rel):
                continue
            stripped = text.strip()
            hits.append({
                "path": rel, "line": int(lineno), "kind": kind,
                "comment": stripped.startswith("#") or
                           stripped.startswith("//"),
                "text": stripped[:160],
            })
    scanned = subprocess.run(
        ["rg", "--files", "-g", "*.rs", "-g", "*.py", "-g", "*.sh", root],
        capture_output=True, text=True, timeout=600)
    n_scanned = len([ln for ln in scanned.stdout.splitlines()
                     if not is_excluded(os.path.relpath(ln, root))])
    code_hits = [h for h in hits if not h["comment"]]
    by_tree = {}
    for h in code_hits:
        tree = h["path"].split(os.sep)[0]
        by_tree[tree] = by_tree.get(tree, 0) + 1
    report = {
        "root": root,
        "files_scanned": n_scanned,
        "raw_deletion_sites_code": len(code_hits),
        "raw_deletion_sites_in_comments": len(hits) - len(code_hits),
        "by_top_tree": dict(sorted(by_tree.items(),
                                   key=lambda kv: -kv[1])),
        "sites": code_hits,
    }
    if out_path:
        with open(out_path, "w") as f:
            f.write(json.dumps(report, indent=1) + "\n")
    print(json.dumps({k: report[k] for k in
                      ("files_scanned", "raw_deletion_sites_code",
                       "raw_deletion_sites_in_comments", "by_top_tree")},
                     indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
