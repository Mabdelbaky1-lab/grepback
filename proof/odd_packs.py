#!/usr/bin/env python3
"""Makes a history whose pack holds differences that no git would choose, but that are right: cuts at every byte, also inside
a letter, copies that overlap or come in any order, long chains. proof/against_git.py compares it: git unpacks the same pack.

  python3 -I proof/odd_packs.py NEW_FOLDER.git SEED VERSIONS tree|chain|two

tree: each version is stored as a difference to any older one. chain: always to the one before. two: a second pack holds the
same versions the other way round, so each one is the base of the other."""
import hashlib, os, random, struct, subprocess, sys, zlib
repo, seed, n, mode = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
if os.path.exists(repo) or mode not in ("tree", "chain", "two"): sys.exit(__doc__)
r = random.Random(seed)
env = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null")
def git(*a, data=None): return subprocess.run(["git", "-C", repo, *a], input=data, check=True, stdout=subprocess.PIPE, env=env).stdout
subprocess.run(["git", "init", "-q", "--bare", "-b", "main", repo], check=True, env=env)

PIECES = ["foo", "bar", "_x", " ", "\n", "é", "错误", "码", "سلام", " ", "(", "→", "😀", "9", "-", "ไทย", "a" * 30, "\u200c", "e\u0301", "\r\n", "useEffect", "\t"]
def text(k): return b"".join(r.choice(PIECES).encode() if r.random() > .03 else bytes([r.randrange(1, 256)]) for _ in range(k))
def size(v):
    out = b""
    while v > 127: out += bytes([v & 127 | 128]); v >>= 7
    return out + bytes([v])
def copy(at, length):
    """The order "take these bytes of the base": a byte that says which numbers follow, then only those that are not zero."""
    sign, out = 128, b""
    numbers = [at >> 8 * i & 255 for i in range(4)] + [(0 if length == 0x10000 else length) >> 8 * i & 255 for i in range(3)]
    for i, b in enumerate(numbers):
        if b: sign |= 1 << i; out += bytes([b])
    return bytes([sign]) + out
def difference(base):
    if r.random() < .5:  # one change at any byte, and both halves are copied
        at = r.randrange(len(base) + 1)
        plan = [(0, at), text(r.randrange(3))[:127], (min(at + r.randrange(6), len(base)), len(base))]
    else:
        plan = []
        for _ in range(r.randrange(1, 9)):
            a = r.randrange(len(base))
            plan.append(text(r.randrange(1, 5))[:127] if r.random() < .35 else (a, r.randrange(a, min(len(base), a + 400)) + 1))
        if len(base) > 200 and r.random() < .5: plan.append((0, len(base)))
    orders, out = b"", b""
    for p in plan:
        if isinstance(p, bytes):
            if p: orders += bytes([len(p)]) + p; out += p
            continue
        a, b = p
        while a < b:
            k = min(b - a, r.choice([0x10000, 0xffff, 1 + r.randrange(300)])); orders += copy(a, k); out += base[a:a + k]; a += k
    if not out or len(out) > 200000: orders, out = copy(0, 5), base[:5]
    return size(len(base)) + size(len(out)) + orders, out

versions, base, stored = [text(200)], [None], [None]
for i in range(1, n):
    if mode != "chain" and r.random() < .05: versions.append(text(150)); base.append(None); stored.append(None); continue
    b = i - 1 if mode == "chain" else r.randrange(max(0, i - 30), i)
    d, out = difference(versions[b])
    while mode == "two" and out in versions: d, out = difference(versions[b])
    versions.append(out); base.append(b); stored.append(d)
names = [hashlib.sha1(b"blob %d\0" % len(v) + v).digest() for v in versions]

def install(order, base, stored, by_name):
    out, places, count = bytearray(b"PACK" + struct.pack(">II", 2, 0)), {}, 0
    for i in order:
        if names[i] in places: continue
        here = places[names[i]] = len(out); count += 1
        data = versions[i] if base[i] is None else stored[i]
        head, rest = (3 if base[i] is None else 7 if by_name else 6) << 4 | len(data) & 15, len(data) >> 4
        while rest: out.append(head | 128); head = rest & 127; rest >>= 7
        out.append(head)
        if base[i] is not None and by_name: out += names[base[i]]
        elif base[i] is not None:
            back = here - places[names[base[i]]]; k = [back & 127]; back >>= 7
            while back: back -= 1; k.insert(0, back & 127 | 128); back >>= 7
            out += bytes(k)
        out += zlib.compress(data)
    out[8:12] = struct.pack(">I", count)
    git("index-pack", "--stdin", data=bytes(out + hashlib.sha1(out).digest()))
install(range(n), base, stored, mode == "two" or r.random() < .5)
if mode == "two":
    back = [None] * n
    for i in range(n - 1):
        a, b = versions[i + 1], versions[i]
        same = min(len(os.path.commonprefix([a, b])), 0xffff); rest = b[same:]
        back[i] = size(len(a)) + size(len(b)) + (copy(0, same) if same else b"") + b"".join(bytes([len(rest[k:k + 127])]) + rest[k:k + 127] for k in range(0, len(rest), 127))
    install(range(n - 1, -1, -1), [i + 1 for i in range(n - 1)] + [None], back, True)
    git("multi-pack-index", "write")
# The history: one version after the other, in four files (chain: one), and sometimes a file goes.
line, day = [], 1500000000
for i in range(n):
    day += r.randrange(3600, 90000); path = b"f%d" % (0 if mode == "chain" else r.randrange(4))
    line.append(b"commit refs/heads/main\ncommitter Test <test@example.invalid> %d +0000\ndata 2\nc\n" % day)
    line.append(b"D %s\n" % path if r.random() < .1 else b"M 100644 %s %s\n" % (names[i].hex().encode(), path))
git("fast-import", "--quiet", "--done", data=b"".join(line) + b"done\n")
git("fsck", "--strict")
print("%d versions, %d of them stored whole" % (n, base.count(None)))
