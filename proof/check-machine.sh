#!/bin/bash
# The build machines: are the files for them right? Started by ./check.sh machine. Needs a program (./build.sh makes one).
# This reads the workflow files and tries the action. `ruby tools/try-workflows.rb` runs their steps, too; that takes some minutes.
. "$(dirname "$0")/env.sh"
[ -x "$gb" ] || cargo build --offline --locked --release || exit 2
scripts() { for f in $(git ls-files -co --exclude-standard '*.sh' '*.command'); do bash -n "$f" || return 1; done; }
# What the site is made of: names, addresses, and the same holes in both languages.
site() { python3 -I - <<'PY'
import csv, glob, json, os, re, sys
bad, holes = [], lambda s: sorted(re.findall(r"\{\w+\}", s))
rows = lambda f: list(csv.reader(open(f, encoding="utf-8")))[1:]
known = {r[0] for r in rows("web/texts.csv")}
for k, en, ar, where in rows("site/texts.csv"):
    if not (en and ar and where) or k in known or holes(en) != holes(ar): bad.append("site/texts.csv: " + k)
for f in glob.glob("samples/*.tsv"):
    for n, l in enumerate(open(f, encoding="utf-8"), 1):
        p = l.rstrip("\n").split("\t")
        if len(p) != 3 or not all(p) or not 1 <= len(p[0].split()) <= 3 or set(holes(p[1] + p[2])) - {"{n}", "{u}", "{most}"} or holes(p[1]) != holes(p[2]): bad.append("%s, line %d" % (f, n))
for f in ("site/projects.json", "site/trial.json"):
    for p in json.load(open(f, encoding="utf-8"))["projects"]:
        if set(p) - {"every", "least", "note"} != {"name", "title", "url", "licence", "on", "looked_at", "start", "not", "words"} or p.get("every", "month") != "month" or set(p.get("note", {"en": 1, "ar": 1})) != {"en", "ar"} or len(p["start"]) > 3 or not p["licence"]: bad.append(f + ": " + p["name"])
        if p["on"] and f == "site/projects.json" and not (p["start"] and os.path.exists("samples/%s.tsv" % p["name"])): bad.append(p["name"] + " is switched on without words")
        if len(set(p["not"])) != len(p["not"]) or any(x.startswith(("/", "./")) or x.endswith("/") for x in p["not"]): bad.append(p["name"] + ": a path")
print("\n".join(bad) or "names, texts and sentences fit"); sys.exit(1 if bad else 0)
PY
}
step "every script can be read" scripts
step "the workflow files, read as GitHub reads them" ruby tools/try-workflows.rb --read
step "the version stands everywhere, and another tag is refused" bash -c 'bash tools/version.sh && ! bash tools/version.sh v0.0.0 2> /dev/null'
step "the list of projects, the texts and the sentences" site
step "the action, with small projects" bash proof/action.sh "$gb"
