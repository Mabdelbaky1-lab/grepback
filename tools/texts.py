#!/usr/bin/env python3
"""web/texts.csv becomes web/texts.js. Stops when a text is empty, stands there twice, or its {holes} differ.
   python3 -I tools/texts.py            (run it after every change of the texts)"""
import csv, json, os, re, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "web"))
T, bad = {"en": {}, "ar": {}}, []
for n, r in enumerate(csv.reader(open("texts.csv", encoding="utf-8"))):
    if n == 0: continue
    if len(r) != 4 or not all(r): bad.append("line %d: %r" % (n + 1, r)); continue
    k, en, ar, _ = r
    holes = lambda s: set(re.findall(r"\{\w+\}", s))
    if k in T["en"]: bad.append("twice: " + k)
    # Arabic says "one" and "two" without a number.
    if holes(en) != holes(ar) and not k.endswith((".one", ".two")): bad.append("holes: " + k)
    if "</" in en + ar: bad.append("a sign of HTML: " + k)
    T["en"][k], T["ar"][k] = en, ar
used = "".join(open(f, encoding="utf-8").read() for f in ("app.js", "one.js", "parts.js", "page.html", "../crates/cli/src/html.rs"))
stem = lambda k: k.rsplit(".", 1)[0]
for k in T["en"]:
    if k not in used and not any("'%s.'" % stem(k) in used or "'%s'" % stem(k) in used for _ in [0]) and not k.startswith("g."): print("not used by the page?", k)
if bad: sys.exit("\n".join(bad))
open("texts.js", "w", encoding="utf-8").write("const TEXTS=" + json.dumps(T, ensure_ascii=False, separators=(",", ":")) + ";")
print(len(T["en"]), "texts")
