#!/usr/bin/env python3
"""Checks numbers of a very large history without fetching that history: each commit is fetched alone and counted.

  python3 -I proof/single_commits.py NUMBERS.json ADDRESS SECONDS

NUMBERS.json holds {"counts": {commit: {word: number}}}, as the list gave them. The commits are taken in the order of the
file until the time is over. git finds the files with the word, the rules of against_git.py count in them."""
import json, os, re, subprocess, sys, tempfile, time
here = os.path.dirname(os.path.abspath(__file__))
# The rules stand only once: in the first part of against_git.py.
source = open(os.path.join(here, "against_git.py"), encoding="utf-8").read()
exec(source[source.index("import argparse"):source.index("# ---- git ---")])

numbers, address, seconds = json.load(open(sys.argv[1]))["counts"], sys.argv[2], int(sys.argv[3])
end = time.time() + seconds
folder = tempfile.mkdtemp(dir=os.environ.get("WORK"))
def git(*a, ok=(0,), **more):
    r = subprocess.run(["git", "-C", folder, *a], stdout=subprocess.PIPE, **more)
    # A git that failed must never look like the number 0.
    if r.returncode not in ok: raise RuntimeError("git %s ended with %d" % (a[0], r.returncode))
    return r.stdout
git("init", "-q", "--bare")
done = wrong = failed = 0
for commit, words_of in numbers.items():
    if time.time() > end: break
    start = time.time()
    try:
        left = max(1, end - time.time() + 40)
        git("fetch", "-q", "--depth=1", address, "%s:refs/heads/c%d" % (commit, done), timeout=left)
        asked = [x for w in words_of for x in ("-e", w)]
        found = git("grep", "-a", "-l", "-z", "-F", *asked, commit, "--", ":/", ok=(0, 1), timeout=left)
        paths = set(f.split(b":", 1)[1] for f in found.split(b"\0") if f)
        names = []
        for entry in git("ls-tree", "-r", "-z", commit).split(b"\0"):
            if entry:
                head, path = entry.split(b"\t", 1); mode, _, name = head.split()
                if path in paths and mode[:3] == b"100" and not path_out(path): names.append(name)
        # All files in one go; one git for each file would take minutes.
        data = git("cat-file", "--batch", input=b"\n".join(names) + b"\n") if names else b""
        n, at = collections.Counter(), 0
        for name in names:
            end_of_head = data.index(b"\n", at)
            size = int(data[at:end_of_head].split()[2])
            text = data[end_of_head + 1:end_of_head + 1 + size]
            at = end_of_head + size + 2
            if not content_out(text):
                here = words(text)
                for w in words_of: n[w] += here[w.encode()]
        for w, ours in words_of.items():
            if n[w] != ours: wrong += 1; print("WRONG", commit, w, "list", ours, "git", n[w])
        done += 1
        print("%s %s: compared in %.0f s" % (commit[:10], words_of, time.time() - start), flush=True)
    except (RuntimeError, subprocess.TimeoutExpired) as e:
        failed += 1; print("not compared:", commit, e, flush=True)
        if failed > 3: break
print("%d of %d commits compared, %d numbers wrong, %d commits not fetched" % (done, len(numbers), wrong, failed))
print("PROJECT single " + ("ok" if done and not wrong else "bad: see above"))
