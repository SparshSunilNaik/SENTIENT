#!/usr/bin/env python3
"""Generate THIRD_PARTY_NOTICES.md from the Rust and web dependencies that ship in the binary.

Run from the repository root after `cargo fetch` and `npm ci` in web/:
    python3 scripts/third_party_notices.py > THIRD_PARTY_NOTICES.md
Copyright lines come from each package's own license files; one full text of every license
in use is appended.
"""
import glob
import json
import os
import re
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REGISTRY = glob.glob(os.path.expanduser("~/.cargo/registry/src/*"))


def copyright_lines(texts):
    out = []
    for t in texts:
        for line in t.splitlines():
            s = line.strip().strip("*#/ ").strip()
            ok = re.match(r"(?i)^copyright\s+(\(c\)|©|\d)", s) or re.match(r"(?i)^(\(c\)|©)\s*\d", s)
            if ok and len(s) < 320 and not re.search(r"(?i)statement|holder|\[yyyy\]|\{yyyy\}|<year>|\[year\]", s):
                if s not in out:
                    out.append(s)
    return out


def license_files(path):
    files = []
    for pat in ("LICENSE*", "LICENCE*", "COPYING*", "UNLICENSE", "OFL*"):
        files += glob.glob(os.path.join(path, pat))
    return sorted(set(f for f in files if os.path.isfile(f)))


def read(p):
    with open(p, encoding="utf-8", errors="replace") as f:
        return f.read()


meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT))
resolved = {n["id"] for n in meta["resolve"]["nodes"]}
crates = sorted(
    (p for p in meta["packages"] if p["id"] in resolved and not p["name"].startswith("sentient")),
    key=lambda p: (p["name"], p["version"]),
)

texts_by_kind = {}


def remember(kind, text):
    texts_by_kind.setdefault(kind, text)


def classify(name, text):
    n = os.path.basename(name).upper()
    t = text[:4000]
    if "SIL OPEN FONT LICENSE" in t.upper():
        return "OFL-1.1"
    if "APACHE LICENSE" in t.upper() and "VERSION 2.0" in t.upper():
        return "Apache-2.0"
    if "Permission is hereby granted, free of charge" in t:
        return "MIT"
    if "This is free and unencumbered software" in t:
        return "Unlicense"
    if "Boost Software License" in t:
        return "BSL-1.0"
    if "UNICODE" in t.upper() and "LICENSE" in t.upper() and "Unicode" in t:
        return "Unicode-3.0"
    if "Redistribution and use in source and binary forms" in t:
        return "BSD-3-Clause" if "Neither the name" in t else "BSD-2-Clause"
    if "This software is provided 'as-is'" in t:
        return "Zlib"
    if "Permission to use, copy, modify, and/or distribute" in t:
        return "ISC/0BSD"
    return None


rows = []
for p in crates:
    src = None
    for r in REGISTRY:
        d = os.path.join(r, f"{p['name']}-{p['version']}")
        if os.path.isdir(d):
            src = d
            break
    texts = []
    if src:
        for f in license_files(src):
            t = read(f)
            texts.append(t)
            k = classify(f, t)
            if k:
                remember(k, t)
    cr = copyright_lines(texts) or ([", ".join(p.get("authors") or [])] if p.get("authors") else [])
    rows.append((p["name"], p["version"], p.get("license") or "see repository", p.get("repository") or "", cr))

web = os.path.join(ROOT, "web")
pkg = json.load(open(os.path.join(web, "package.json")))
lock = json.load(open(os.path.join(web, "package-lock.json")))
# Runtime (bundled) npm packages: the declared dependencies and everything they pull in.
todo = list(pkg.get("dependencies", {}))
seen = set()
npm_rows = []
while todo:
    name = todo.pop()
    if name in seen:
        continue
    seen.add(name)
    entry = lock["packages"].get(f"node_modules/{name}")
    if not entry or entry.get("dev"):
        continue
    todo += list((entry.get("dependencies") or {}).keys())
    d = os.path.join(web, "node_modules", name)
    texts = []
    for f in license_files(d):
        t = read(f)
        texts.append(t)
        k = classify(f, t)
        if k:
            remember(k, t)
    pj = json.load(open(os.path.join(d, "package.json")))
    lic = pj.get("license") if isinstance(pj.get("license"), str) else "see package"
    npm_rows.append((name, entry.get("version", pj.get("version")), lic, (pj.get("repository") or {}).get("url", "") if isinstance(pj.get("repository"), dict) else pj.get("repository", ""), copyright_lines(texts)))
npm_rows.sort()

print("# Third-party notices\n")
print("SENTIENT's release binary embeds the web interface and is built from the open-source packages below.")
print("Each is used under its own license; SENTIENT itself is not licensed for reuse (no license is granted).")
print("Copyright lines are taken from each package's license files. The full text of every license named here is at the end.\n")
print("## Fonts (embedded in the interface)\n")
for name, ver, lic, repo, cr in npm_rows:
    if name.startswith("@fontsource"):
        print(f"- **{name}** {ver}, {lic}. " + ("; ".join(cr) if cr else ""))
print("\nThe fonts are licensed under the SIL Open Font License 1.1, reproduced in full below.\n")
print("## Web interface (bundled JavaScript)\n")
print("| Package | Version | License | Copyright |\n|---|---|---|---|")
for name, ver, lic, repo, cr in npm_rows:
    if not name.startswith("@fontsource"):
        print(f"| {name} | {ver} | {lic} | {'; '.join(cr) or '—'} |")
print("\n## Rust crates (compiled into the server)\n")
print("The list comes from the full resolved dependency graph, so it also includes platform-specific crates that are only built on some operating systems. SQLite itself is bundled through `libsqlite3-sys` and is in the public domain.\n")
print("| Crate | Version | License | Copyright |\n|---|---|---|---|")
for name, ver, lic, repo, cr in rows:
    c = "; ".join(cr).replace("|", "/") if cr else "—"
    print(f"| {name} | {ver} | {lic} | {c} |")
print("\n## License texts\n")
for kind in ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "Zlib", "ISC/0BSD", "BSL-1.0", "Unicode-3.0", "Unlicense", "OFL-1.1"]:
    if kind in texts_by_kind:
        print(f"### {kind}\n\n```text\n{texts_by_kind[kind].strip()}\n```\n")
