#!/usr/bin/env python3
"""Makes a large invented history: python3 -I proof/invent.py NEW_FOLDER.git CHANGES [COPIES]

The text is that of Python's own library, read from the Python that runs this script, so none of it lies in this project.
The history is invented: pieces of the files come, go and change their words, from 2005 to the end of 2026. The same Python
gives the same history again. COPIES: so many times as many files (one copy: about 540)."""
import os, pathlib, random, re, subprocess, sys, sysconfig
out, commits, copies = sys.argv[1], int(sys.argv[2]), int((sys.argv + ["1"])[3])
if os.path.exists(out): sys.exit(out + " is there already")
r = random.Random(2026)
src = pathlib.Path(sysconfig.get_paths()["stdlib"])
env = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null")
subprocess.run(["git", "init", "-q", "--bare", "-b", "main", out], check=True, env=env)
START, END = 1104537600, 1796083200
texts = []
for p in sorted(src.rglob("*.py")):
    if "site-packages" in str(p) or not 1500 < p.stat().st_size < 260000: continue
    try: texts.append((p.relative_to(src).as_posix(), p.read_text("utf-8").split("\n")))
    except UnicodeDecodeError: continue
files = []
for copy in range(copies):
    for name, lines in texts:
        blocks, i = [], 0
        while i < len(lines): n = r.randint(3, 25); blocks.append("\n".join(lines[i:i + n])); i += n
        # The name, the pieces, which of them are there, and what a piece was changed to.
        files.append([("copy%d/" % copy if copy else "") + name, blocks, [r.random() < 0.35 for _ in blocks], {}])
words = re.compile(r"[A-Za-z_]{5,}")
def text(f): return ("\n".join(f[3].get(i, b) for i, b in enumerate(f[1]) if f[2][i]) + "\n").encode()
p = subprocess.Popen(["git", "fast-import", "--quiet"], stdin=subprocess.PIPE, cwd=out, env=env); w = p.stdin.write
def commit(n, changed):
    day, title = START + (END - START) * n // commits, b"change %d" % n
    w(b"commit refs/heads/main\nmark :%d\ncommitter Test <test@example.invalid> %d +0000\ndata %d\n%s\n" % (n + 1, day, len(title), title))
    for f in changed: d = text(f); w(b"M 100644 inline %s\ndata %d\n" % (f[0].encode(), len(d))); w(d); w(b"\n")
commit(0, files)
for n in range(1, commits):
    changed = r.sample(files, min(len(files), 1 + int(r.expovariate(0.7))))
    for f in changed:
        for _ in range(r.randint(1, 3)):
            i = r.randrange(len(f[1]))
            if not f[2][i]: f[2][i] = True
            elif r.random() < 0.25: f[2][i] = False
            elif i in f[3]: del f[3][i]
            else:
                found = words.findall(f[1][i])
                if len(found) > 1: a, b = r.sample(found, 2); f[3][i] = re.sub(r"\b%s\b" % a, b, f[1][i])
    commit(n, changed)
p.stdin.close()
if p.wait(): sys.exit("git fast-import failed")
# `git fast-import` stores each version as a difference to the file that came just before it, whichever that is. No server and
# no `git gc` leaves a history like that. So it is packed once more, as they do it.
subprocess.run(["git", "repack", "-adfq", "--window=10", "--depth=50"], check=True, cwd=out, env=env)
print("%d files, %d changes" % (len(files), commits))
