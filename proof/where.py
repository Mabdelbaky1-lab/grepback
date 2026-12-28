#!/usr/bin/env python3
"""What lies behind the numbers of a word, for whoever writes a sentence about it (samples/NAME.tsv): in which folders it stands
today, in which lines it stood first, and which changes took most of it away or brought most of it.

  python3 -I proof/where.py GREPBACK REPOSITORY [--not PATH ...] WORD ...
  WORD:PATH,PATH also names the commits that changed it there; "some+words" only counts the lines with this piece of text today

It prints the first line of each commit message, so its answer is for the writer and not for a page."""
import collections, os, subprocess, sys
a = sys.argv[1:]; program, repo = a.pop(0), a.pop(0); extra = []
while a and a[0] == "--not": extra += a[:2]; del a[:2]
run = lambda *x: subprocess.run(x, stdout=subprocess.PIPE, env=dict(os.environ, GREPBACK_PROOF="1", LC_ALL="C")).stdout.decode("utf-8", "replace")
git = lambda *x: run("git", "-C", repo, *x)
line = git("rev-list", "--first-parent", "--reverse", "HEAD").split()
for asked in a:
    if "+" in asked:
        lines = git("grep", "-I", "-i", "-c", "-F", "-e", asked.replace("+", " "), "HEAD").splitlines()
        print("== lines with \"%s\" today: %d, for example in %s" % (asked.replace("+", " "), sum(int(l.rsplit(":", 1)[1]) for l in lines), ", ".join(l.split(":")[1] for l in lines[:6]))); continue
    word, _, paths = asked.partition(":")
    hits = [tuple(map(int, l.split())) for l in run(program, "-C", repo, *extra, "--proof-hits", "--", word).splitlines()]
    now, sums = 0, []
    for step, n in hits: sums.append((n, step, now, now + n)); now += n
    print("== %s: %d now" % (word, now))
    where = collections.Counter()
    for l in git("grep", "-I", "-c", "-w", "-F", "-e", word, "HEAD").splitlines():
        _, path, n = l.split(":", 2) if l.count(":") == 2 else (0, l.split(":", 1)[1].rsplit(":", 1)[0], l.rsplit(":", 1)[1])
        where["/".join(path.split("/")[:-1][:2]) or path] += int(n)
    print("   lines today: " + ", ".join("%s %d" % x for x in where.most_common(14)))
    if hits:
        first = git("grep", "-I", "-w", "-F", "-e", word, line[hits[0][0]]).splitlines()
        print("   first in %s: %s" % (git("log", "-1", "--format=%cs", line[hits[0][0]]).strip(), " | ".join(" ".join(l.split(":", 1)[1].split())[:140] for l in first[:4])))
    for n, step, before, after in sorted(sums)[:5] + sorted(sums)[-2:]:
        print("   %s %s  %d -> %d  %s" % (git("log", "-1", "--format=%cs", line[step]).strip(), line[step][:12], before, after, git("log", "-1", "--format=%s", line[step]).strip()[:110]))
    if paths:
        print("   in " + paths + ":")
        for l in git("log", "--no-merges", "--format=   %cs %h %s", "-S" + word, "HEAD", "--", *paths.split(",")).splitlines()[:12]: print(l[:150])
