#!/usr/bin/env python3
"""The times that the first page names: python3 -I proof/times.py GREPBACK REPOSITORY WORD
Each command runs once to warm up and then five times; the middle one counts. git gets the same word on the same line of
history, in its quickest forms: one process, ten processes that share the history, and only the newest change with the word.
Nothing else should run on the computer: the load is printed at both ends."""
import os, subprocess, sys, tempfile, time
gb, repo, word = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), sys.argv[3]
runs, ten = 5, 10
def middle(name, run):
    run(); t = []
    for _ in range(runs):
        a = time.perf_counter(); run(); t.append(time.perf_counter() - a)
    t.sort(); print("%-58s %9.1f ms   (%.1f to %.1f)" % (name, 1e3 * t[runs // 2], 1e3 * t[0], 1e3 * t[-1])); sys.stdout.flush()
def call(*a, stdin=None): return lambda: subprocess.run(a, stdin=stdin, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True)
steps = subprocess.run(["git", "-C", repo, "rev-list", "--first-parent", "HEAD"], stdout=subprocess.PIPE, check=True).stdout.decode().split()
print("%s, %d changes, %d processors, %s, load %.1f" % (word, len(steps), os.cpu_count(), time.strftime("%d %B %Y"), os.getloadavg()[0]))
with tempfile.TemporaryDirectory() as t:
    ours = [gb, "-C", repo, "--list-dir", t]
    middle("grepback, first question: all words are counted", call(*ours, "--fresh", word))
    middle("the same with one thread", call(*ours, "--fresh", "--threads", "1", word))
    middle("grepback, every later question", call(*ours, word))
    middle("grepback --why", call(*ours, word, "--why"))
    middle("grepback --was", call(*ours, word, "--was"))
    log = ["git", "-C", repo, "log", "--first-parent", "-m", "--no-renames", "--format=%H", "-S" + word]
    middle("git log -S, the main line", call(*log))
    parts, size = [], -(-len(steps) // ten)
    for k in range(ten):
        parts.append(os.path.join(t, "part%d" % k)); open(parts[-1], "w").write("\n".join(steps[k * size:(k + 1) * size]) + "\n")
    def together():
        all_ = [subprocess.Popen(log + ["--no-walk=unsorted", "--stdin"], stdin=open(p), stdout=subprocess.PIPE) for p in parts]
        return sorted(x for p in all_ for x in p.communicate()[0].split())
    assert together() == sorted(subprocess.run(log, stdout=subprocess.PIPE).stdout.split()), "the ten together must find the same"
    middle("git log -S, shared by %d processes" % ten, together)
    middle("git log -1 -S: only the newest change", call(*log, "-1"))
print("load %.1f" % os.getloadavg()[0])
