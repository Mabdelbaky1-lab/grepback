#!/usr/bin/env python3
"""Proves the counts against git itself. Shares no code with grepback: the rules are written down here a second time.

  python3 -I proof/against_git.py GREPBACK REPOSITORY [--steps 200] [--words 200] [--seed 1] [--tip REV] [--not PATH ...]

1. Steps chosen by chance: every word of every file of that commit, as git gives the files, against the list.
2. Words chosen by chance: first use and end against `git log -S` with whole words.
It ends with 0 when everything is equal."""
import argparse, collections, json, os, random, re, subprocess, sys, time, unicodedata

# ---- the rules, a second time -------------------------------------------------------------------------------------
TIGHT = [(0x0E00, 0x0EFF), (0x1000, 0x109F), (0x1780, 0x17FF), (0x3005, 0x3007), (0x3040, 0x30FF), (0x31F0, 0x31FF),
         (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF), (0xFF66, 0xFF9F), (0x20000, 0x3FFFF)]
DRESS = [(0x20D0, 0x20FF), (0xFE00, 0xFE0F), (0xE0100, 0xE01EF)]
HAN = [r for r in TIGHT if r[0] in (0x3400, 0x4E00, 0xF900, 0x20000)]
within = lambda c, table: any(a <= c <= b for a, b in table)
kinds = {}
def kind(ch):
    """0: between words, 1: part of a word, 2: a word by itself (scripts without spaces)."""
    if ch in kinds: return kinds[ch]
    c = ord(ch)
    if c < 128: k = int(ch.isalnum() or ch == "_")
    else:
        letter = c == 0x200C or within(c, HAN) or unicodedata.category(ch)[0] in "LMN" and not within(c, DRESS)
        k = 0 if not letter else 2 if within(c, TIGHT) else 1
    kinds[ch] = k
    return k
RUN = re.compile(rb"[A-Za-z0-9_\x80-\xff]+")
def words(data):
    n = collections.Counter()
    for run, times in collections.Counter(RUN.findall(data)).items():
        if run.isascii():
            if len(run) <= 100: n[run] += times
        else:
            for w, m in letter_by_letter(run).items(): n[w] += m * times
    return n
def letter_by_letter(run):
    n = collections.Counter()
    word, before = "", ""
    for ch in run.decode("utf-8", "replace") + " ":
        k = kind(ch)
        if k != 1 and word:
            if len(word.encode()) <= 100: n[word.encode()] += 1
            word = ""
        if k == 1: word += ch
        if k == 2:
            n[ch.encode()] += 1
            if before: n[(before + ch).encode()] += 1
        before = ch if k == 2 else ""
    return n
LOCKS = set("""package-lock.json npm-shrinkwrap.json yarn.lock pnpm-lock.yaml bun.lock bun.lockb deno.lock Cargo.lock poetry.lock
uv.lock pdm.lock Pipfile.lock Gemfile.lock composer.lock go.sum go.work.sum flake.lock mix.lock Podfile.lock pubspec.lock
packages.lock.json Package.resolved gradle.lockfile""".encode().split())
COPIES = set(b"node_modules bower_components vendor third_party third-party thirdparty Godeps".split())
SMALL = (b".min.js", b".min.mjs", b".min.css", b".js.map", b".mjs.map", b".css.map")
def path_out(path):
    *folders, name = path.split(b"/")
    if any(path == n or path.startswith(n + b"/") for n in NOT): return True
    return name in LOCKS or name.endswith(SMALL) or any(f in COPIES for f in folders)
def content_out(data):
    if b"\0" in data[:8000] or len(data) > 2 << 20: return True
    at = 0
    while at < 64 << 10 and at < len(data):
        end = data.find(b"\n", at)
        if end < 0: end = len(data)
        if end - at > 5000: return True
        at = end + 1
    return False

# ---- git ----------------------------------------------------------------------------------------------------------
ap = argparse.ArgumentParser()
ap.add_argument("program"); ap.add_argument("repository")
ap.add_argument("--steps", type=int, default=200); ap.add_argument("--words", type=int, default=200)
ap.add_argument("--regex", type=int, default=10); ap.add_argument("--seed", type=int, default=1); ap.add_argument("--tip", default="HEAD"); ap.add_argument("--list-dir", dest="list")
ap.add_argument("--not", dest="leave", action="append", default=[], help="a path that is left out; can be given again")
ap.add_argument("--grep", nargs="*", help="only these words, with git grep: at their height, at their end, at the newest change and at --steps others"); ap.add_argument("--seconds", type=int, default=600)
a = ap.parse_args()
chance = random.Random(a.seed)
extra = ["--tip", a.tip] + (["--list-dir", a.list] if a.list else []) + sum((["--not", n] for n in a.leave), [])
NOT = [n.encode().rstrip(b"/") for n in a.leave]
def git(*args):
    env = dict(os.environ, LC_ALL="C")
    return subprocess.run(["git", "-C", a.repository, *args], stdout=subprocess.PIPE, check=True, env=env).stdout
def engine(*args):
    return subprocess.run([a.program, "-C", a.repository, *extra, *args], stdout=subprocess.PIPE, env=dict(os.environ, GREPBACK_PROOF="1")).stdout
line = git("rev-list", "--first-parent", "--reverse", a.tip).decode().split()
numbers = {c: k for k, c in enumerate(line)}
cat = subprocess.Popen(["git", "-C", a.repository, "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
known = {}
def of_blob(name):
    if name not in known:
        cat.stdin.write(name + b"\n"); cat.stdin.flush()
        head = cat.stdout.readline().split()
        data = cat.stdout.read(int(head[2])); cat.stdout.read(1)
        known[name] = None if content_out(data) else words(data)
    return known[name]
def stays():
    """A file that its content leaves out once is left out for its whole stay: for each such file the steps from..to."""
    history, bad = collections.defaultdict(list), set()
    raw = git("log", "--first-parent", "-m", "--reverse", "--raw", "-z", "--no-abbrev", "--no-renames", "--format=%x01%H", a.tip)
    at = {c.encode(): k for k, c in enumerate(line)}
    step, parts = None, raw.split(b"\0")
    k = 0
    while k < len(parts):
        x = parts[k].strip(b"\n"); k += 1
        if x.startswith(b"\x01"): step = at[x[1:41]]; x = x[41:].strip(b"\n")
        if x.startswith(b":"):
            old, new, _, name, _ = x[1:].split(b" "); path = parts[k]; k += 1
            here = new[:3] == b"100"
            if (here or old[:3] == b"100") and not path_out(path): history[path].append((step, name if here else None))
    names = sorted({n for h in history.values() for _, n in h if n})
    for n in names:
        cat.stdin.write(n + b"\n"); cat.stdin.flush()
        size = int(cat.stdout.readline().split()[2]); data = cat.stdout.read(size); cat.stdout.read(1)
        if content_out(data): bad.add(n)
    out = collections.defaultdict(list)
    for path, h in history.items():
        start, wrong = None, False
        for step, name in h + [(len(line), None)]:
            if name is None:
                if wrong: out[path].append((start, step))
                start, wrong = None, False
            else:
                if start is None: start = step
                wrong |= name in bad
    return out
left_out = {}
def files(commit):
    step = numbers[commit]
    for path, name in all_files(commit):
        if not any(x <= step < y for x, y in left_out.get(path, ())): yield path, name
def all_files(commit):
    for entry in git("ls-tree", "-r", "-z", commit).split(b"\0"):
        if entry:
            head, path = entry.split(b"\t", 1)
            mode, what, name = head.split()
            if mode[:3] == b"100" and not path_out(path): yield path, name

def counts_at(word, step):
    return sum(n for s, n in hits_of(word) if s <= step)
hits_known = {}
def hits_of(word):
    if word not in hits_known:
        hits_known[word] = [tuple(map(int, l.split())) for l in engine("--proof-hits", "--", word).decode().splitlines()]
    return hits_known[word]

# ---- 0. for very large projects: a few words at steps chosen by chance, counted by `git grep` ----------------------
if a.grep:
    left = json.loads(engine("--left-out", "--json"))["files"]
    without = [":(exclude,top,literal)" + f["path"].rstrip("/") for f in left]
    # The steps that a page names: the newest one, and for each word its height, its end and the change before that.
    named = {len(line) - 1}
    for w in a.grep:
        sums, at = [], 0
        for step, n in hits_of(w): at += n; sums.append((step, at))
        if not sums: sys.exit("%s is not in the list" % w)
        named.add(max(sums, key=lambda x: (x[1], -x[0]))[0])
        if not at: named.update((sums[-1][0], sums[-1][0] - 1))
    picked = sorted(named) + [s for s in chance.sample(range(len(line)), min(a.steps, len(line))) if s not in named]
    wrong, done, start = 0, 0, time.time()
    # -w -F goes through every file once for each word. One pattern for all of them finds the same in a tenth of the time.
    how = ["-w", "-F", "-e", a.grep[0]] if len(a.grep) == 1 else ["-P", "-e", "(?<![A-Za-z0-9_])(?:%s)(?![A-Za-z0-9_])" % "|".join(map(re.escape, a.grep))]
    for step in picked:
        if time.time() - start > a.seconds: break
        text = subprocess.run(["git", "-C", a.repository, "grep", "-I", "-o", "-h", *how,
                               line[step], "--", ":/", *without], stdout=subprocess.PIPE, env=dict(os.environ, LC_ALL="C"))
        # A git that failed must never look like the number 0.
        if text.returncode > 1: sys.exit("git grep ended with %d: nothing was compared" % text.returncode)
        theirs = collections.Counter(text.stdout.split())
        for w in a.grep:
            mine = counts_at(w, step)
            if mine != theirs[w.encode()]:
                wrong += 1; print("WRONG", w, "at step", step, line[step], "grepback", mine, "git grep", theirs[w.encode()])
        done += 1
    print("%d steps, %d words each, against git grep: %d wrong" % (done, len(a.grep), wrong))
    if done < len(named): print("no time was left for the %d steps that the page names" % len(named))
    sys.exit(1 if wrong or done < len(named) else 0)

# ---- 1. every word at steps chosen by chance ----------------------------------------------------------------------
# Only the files of two neighbouring steps are kept in memory: large projects have hundreds of thousands of versions.
left_out = stays()
print("%d files are left out for a stay because of their content" % len(left_out), flush=True)
picked = sorted(set(chance.sample(range(len(line)), min(a.steps, len(line))) + [len(line) - 1]))
bad = compared = done = 0
every, last, start = set(), collections.Counter(), time.time()
for part in range(0, len(picked), 4):
    if time.time() - start > a.seconds: break
    now = picked[part:part + 4]
    theirs, step = {}, None
    for l in engine("--proof-counts", *map(str, now)).split(b"\n")[:-1]:
        if l.startswith(b"step "):
            _, n, commit = l.split(); step = int(n); theirs[step] = {}
            if commit.decode() != line[step]: sys.exit("step %d is another commit" % step)
        else:
            n, w = l.split(b" ", 1); theirs[step][w] = int(n)
    for step in now:
        mine, here = collections.Counter(), {}
        for path, name in files(line[step]):
            here[name] = of_blob(name)
            if here[name]: mine.update(here[name])
        known = here
        compared += len(mine); done += 1
        every.update(mine)
        if step == len(line) - 1: last = mine
        if step not in theirs or mine != theirs[step]:
            bad += 1
            t = theirs.get(step, {})
            wrong = [(w, mine.get(w, 0), t.get(w, 0)) for w in set(mine) | set(t) if mine.get(w, 0) != t.get(w, 0)]
            print("WRONG at step", step, line[step], len(wrong), "words, for example", wrong[:5])
print("%d steps, %d words compared, %d steps wrong" % (done, compared, bad), flush=True)
if done < len(picked) and part: print("(no time for the other %d steps)" % (len(picked) - done))
if not last:
    for path, name in files(line[-1]): last.update(of_blob(name) or {})

# ---- 2. first use and end against git log -S ----------------------------------------------------------------------
left = json.loads(engine("--left-out", "--json"))["files"]
without = [":(exclude,top,literal)" + f["path"].rstrip("/") for f in left]
name_like = re.compile(rb"[A-Za-z_][A-Za-z0-9_]{2,}")
every = [w for w in every if name_like.fullmatch(w)]
gone = sorted(w for w in every if w not in last)
here = sorted(w for w in every if w in last)
# git's search for whole words is forty times slower than its search for letters. So nearly all words of the sample are
# those that are not a part of any longer word (then both searches mean the same), and a few are any words.
heap = b"\n".join(every)
def alone(words, n):
    out = []
    for w in chance.sample(words, min(len(words), 40 * n)):
        if len(out) < n and heap.count(w) == 1: out.append(w)
    return out
half = a.words // 2
sample = [(w, False) for w in alone(gone, half) + alone(here, a.words - half)]
sample += [(w, True) for w in chance.sample(gone, min(a.regex // 2, len(gone))) + chance.sample(here, min(a.regex // 2, len(here)))]
def number(w, step):
    """How often the word is there after a step: git finds the files, the rules above count."""
    if step < 0: return 0
    found = subprocess.run(["git", "-C", a.repository, "grep", "-a", "-l", "-z", "-F", "-e", w, line[step], "--", ":/"], stdout=subprocess.PIPE).stdout
    names = set(f.split(b":", 1)[1] for f in found.split(b"\0") if f)
    return sum((of_blob(n) or {}).get(w, 0) for p, n in files(line[step]) if p in names)
wrong = by_hand = goners = tried = 0
start = time.time()
side = rb"[^A-Za-z0-9_\x80-\xff]"
for w, whole in sample:
    if time.time() - start > a.seconds: break
    tried += 1; goners += w not in last
    how = ["--pickaxe-regex", b"-S(^|" + side + b")" + w + b"(" + side + b"|$)"] if whole else [b"-S" + w]
    found = git("log", "--first-parent", "-m", "--no-renames", "--format=%H", *how, a.tip, "--", ":/", *without).decode().split()
    answer = json.loads(engine("--json", "--points", "1", "--", w.decode()))["words"][0]
    mine = (answer["first"]["commit"], answer["left"] and answer["left"]["commit"]) if answer["first"] else (None, None)
    theirs = (found[-1], None if w in last else found[0]) if found else (None, None)
    if mine != theirs:
        # git was asked without the files that were ever left out, and it may have found longer words. Then the files
        # decide: the word must be there right after our first step and not before, there before our last one and not
        # after, and nowhere at the steps that git names outside of that time.
        by_hand += 1
        at = {c: k for k, c in enumerate(line)}
        first, end = at.get(mine[0]), at.get(mine[1], len(line))
        good = first is not None and number(w, first) > 0 and number(w, first - 1) == 0
        good = good and (mine[1] is None) == (w in last) and (mine[1] is None or number(w, end) == 0 and number(w, end - 1) > 0)
        good = good and not any(number(w, at[c]) for c in found if at[c] < first or at[c] >= end)
        if not good:
            wrong += 1
            print("DIFFERENT", w.decode(), "grepback", mine, "git", theirs)
print("%d words against git log -S (%d of them gone), %d decided by the files, %d different" % (tried, goners, by_hand, wrong))
sys.exit(1 if bad or wrong or not done else 0)
