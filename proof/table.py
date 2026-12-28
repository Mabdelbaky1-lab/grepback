#!/usr/bin/env python3
"""The answers about python-stdnum that must never change: python3 -I proof/table.py GREPBACK REPOSITORY
The newest change must be eca9f52222a97270f7774092e6a7765f6e92eaf1. The table stands in the plan, chapter 6; a new question
gets a new line here. It ends with 1 when an answer is another one."""
import json, os, re, subprocess, sys, tempfile
gb, repo = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
TIP = "eca9f52222a97270f7774092e6a7765f6e92eaf1"
bad = seen = 0
def ask(*a):
    r = subprocess.run([gb, "-C", repo, "--tip", TIP, *a], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return r.returncode, " ".join((r.stdout + r.stderr).decode().split())
def told(*a): return json.loads(ask(*a, "--json")[1])
def same(what, got, want):
    global bad, seen
    seen += 1
    if got != want: bad += 1
    print(("ok     " if got == want else "WRONG  ") + what + ("" if got == want else ": %r, not %r" % (got, want)))
def says(what, a, *parts, code=0):
    got, text = ask(*a)
    same(what, (got, [p for p in parts if p not in text]), (code, []))
short = lambda s: s and (s["date"], s["commit"][:7])
def word(w): return told(w)["words"][0]

b = word("Boston")
same("Boston: came, gone, most, now", (short(b["first"]), short(b["left"]), b["peak"]["count"], b["now"], b["status"]), (("2010-07-23", "7d2f15a"), ("2026-05-03", "5d4ad17"), 526, 0, "gone"))
y = told("Boston", "--why")
same("Boston: the files that lost it, and where it still stands", (y["change"]["files_changed"], y["still_in_uncounted_files"]), (524, {"count": 3, "path": "stdnum/oui.dat"}))
says("Boston: 526 to 0", ["Boston"], "Gone 3 May 2026, 526 to 0", "still stands in files that are not counted: 3 times, for example in stdnum/oui.dat")
says("isdigit --to isdigits", ["isdigit", "--to", "isdigits"], "8 left of 134. No date: it is becoming more. Since 29 Apr 2019 isdigit went from 6 to 8.", "isdigits is here 379 times.")
says("nosetests --why", ["nosetests", "--why"], "Gone with 8a28e38, 4 Jul 2022", "Switch from nose to pytest", "setup.cfg 1 to 0", "tox.ini 1 to 0")
d = word("donwload")
same("donwload", (d["peak"]["count"], short(d["left"])), (4, ("2021-08-10", "48bfd84")))
s = word("Serviços")
same("Serviços: back three times", (s["times_gone"], s["now"]), (3, 2))
same("http, https, pytest", [word(w)["now"] for w in ("http", "https", "pytest")], [58, 1383, 6])
says("--new 2.2", ["--new", "2.2"], ": 22 changes.", "Here for the first time: 394 words", "Gone: 5 words")
says("isdigit --at-most 7", ["isdigit", "--at-most", "7"], "MORE isdigit: 8 now, 7 allowed", code=1)
says("isdigit --at-most 8", ["isdigit", "--at-most", "8"], "ok isdigit: 8 now, 8 allowed")
says("zebra", ["zebra"], "zebra was never here.", "and on no branch, merged or not", "Not counted, but searched for this answer: 3 files", code=1)
same("zebra: the word for it", word("zebra")["status"], "never")
says("Serviços --why", ["Serviços", "--why"], "Taken out 3 times, the last time with", "Came back with")
says("Boston --was", ["Boston", "--was"], "Boston: gone since 3 May 2026. Here from 23 Jul 2010, at most 526 times.", 'Taken out by 5d4ad17: "Update LGPL to latest 2.1 version"', "not counted: 3 times, for example in stdnum/oui.dat")
says("Serviços --was", ["Serviços", "--was"], "here now, 2 times", "taken out 3 times, last on 14 Oct 2018 by a68f3ca", "Back since 3 Oct 2021 with d5cba0a")
says("zebra --was", ["zebra", "--was"], "zebra: never here. Not in any text file of any change, and on no branch, merged or not.", code=1)
w = told("Boston", "nosetests", "zebra", "Shenzhen", "--was")["words"]
same("--was as fields", [(x["status"], x["why_commit"] and x["why_commit"][:7], len(x["text"]) <= 600) for x in w], [("gone", "5d4ad17", True), ("gone", "8a28e38", True), ("never", None, True), ("only_in_uncounted", None, True)])
f = told("--left-out")["files"]
same("--left-out", (len(f), sum(1 for x in f if x["now"])), (4, 3))
with tempfile.TemporaryDirectory() as t:
    page = os.path.join(t, "x.page")
    ask("--page", page, "Boston")
    raw = open(page, "rb").read(); h = json.loads(raw[20:20 + int.from_bytes(raw[16:20], "little")])
    same("the page: words, hidden words, versions", (h["words"], h["hidden_keys"], len(h["tags"])), (57495, 235, 35))
    html = os.path.join(t, "x.html"); ask("--page", html, "Boston")
    same("the page: 1.2 MB", round(os.path.getsize(html) / 1e6, 1), 1.2)
print("%d answers, %d wrong" % (seen, bad))
sys.exit(1 if bad else 0)
