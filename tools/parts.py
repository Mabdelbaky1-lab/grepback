#!/usr/bin/env python3
"""The page in parts, a second time and by itself: reads both forms, makes parts from the one file, and compares them.

  python3 -I tools/parts.py make PAGE FOLDER [--block BYTES] [--file BYTES]     PAGE: made by grepback --page, .html or .page
  python3 -I tools/parts.py compare PAGE FOLDER                                 ends with 1 when anything differs

It is not a part of the program (`page::make_parts` is). It makes `samples/parts`, and `compare` is a test for the
program: every word, change, version and last line of the parts must be the same as in the one file."""
import base64, hashlib, json, os, re, struct, sys, zlib
MAGIC = b"grepback page 2\n"
ROOM = 128 << 10  # bytes of a file of words or last lines, as in page.rs
unpack = lambda b: zlib.decompress(b, -15)
def squeeze(b):
    z = zlib.compressobj(9, zlib.DEFLATED, -15)
    return z.compress(b) + z.flush()
# The order of words, as page.rs has it: lower case, a zero, the word.
key = lambda w: "".join(c.lower() for c in w).encode() + b"\0" + w.encode()

class Take:
    def __init__(self, b): self.b, self.i = b, 0
    def number(self):
        v = shift = 0
        while True:
            x = self.b[self.i]; self.i += 1; v |= (x & 127) << shift; shift += 7
            if x < 128: return v
    def bytes(self, n): self.i += n; return self.b[self.i - n:self.i]
    def more(self): return self.i < len(self.b)
def number(v):
    out = bytearray()
    while v > 127: out.append(v & 127 | 128); v >>= 7
    out.append(v)
    return bytes(out)

def words_of(raw, whole=True):
    """Of each word in a block: its key, the bytes behind the key, in how many files, its changes [(step, change)].
    Without `whole` the changes are only passed by."""
    t, last = Take(raw), b""
    while t.more():
        same = t.number(); last = last[:same] + t.bytes(t.number()); start = t.i
        files, at, hits, i = t.number(), 0, [], 0
        n_hits = t.number(); i = t.i
        # The one loop that runs for every change of a word, so it stands here and not in `Take`.
        for _ in range(n_hits):
            v = raw[i]; i += 1
            if v > 127:
                v &= 127; shift = 7
                while True:
                    x = raw[i]; i += 1; v |= (x & 127) << shift; shift += 7
                    if x < 128: break
            n = 1
            if v & 2:
                n = raw[i]; i += 1
                if n > 127:
                    n &= 127; shift = 7
                    while True:
                        x = raw[i]; i += 1; n |= (x & 127) << shift; shift += 7
                        if x < 128: break
            if whole: at += v >> 2; hits.append((at, -n if v & 1 else n))
        t.i = i
        yield last, raw[start:i], files, hits
def block_of(words):
    out, last = b"", b""
    for k, rest in words:
        same = len(os.path.commonprefix([last, k])); out += number(same) + number(len(k) - same) + k[same:] + rest; last = k
    return out

def read_page(path):
    b = open(path, "rb").read()
    if not b.startswith(MAGIC): b = base64.b64decode(re.search(rb'<script type="text/plain" id="data">([^<]*)<', b).group(1))
    if not b.startswith(MAGIC): sys.exit("this is no page of form 2: " + path)
    base = 20 + struct.unpack("<I", b[16:20])[0]; head = json.loads(b[20:base])
    block = lambda at, n: unpack(b[base + at:base + at + n])
    return head, (block(at, n) for _, at, n in head["word_blocks"]), [block(*x) for x in head["step_blocks"]], json.loads(block(*head["last_block"]))
def read_parts(folder):
    head = json.load(open(os.path.join(folder, "head.json"), encoding="utf-8")); known = {}
    if head.get("parts") is not True: sys.exit("head.json does not say that these are parts")
    def block(file, at, n):
        name = head["files"][file]
        if name not in known:
            known.clear()  # the blocks of a file are read one after the other, and all files together are too much
            known[name] = open(os.path.join(folder, name + ".bin"), "rb").read()
            if name[2:] != hashlib.sha256(known[name]).hexdigest()[:16]: sys.exit("the name of %s does not fit its content" % name)
        if at + n > len(known[name]): sys.exit("a block behind the end of " + name)
        return unpack(known[name][at:at + n])
    last = {"still": {}, "last": {}}
    for _, *where in head["last_blocks"]:
        for k, v in json.loads(block(*where)).items(): last[k].update(v)
    return head, (block(*x[1:]) for x in head["word_blocks"]), [block(*x) for x in head["step_blocks"]], last, lambda x: json.loads(block(*x[1:]))

def since(tags, words, versions=12):
    """What came for the first time and what went since a version, by the rule of the page (`since` in web/app.js): words of
    files written by hand, those in most files first. The number is the count now, or the last one before the word went."""
    out = []
    for step, name, *beside in tags[max(0, len(tags) - versions):]:  # a version made on a branch beside the main line has a 1 at its end
        came, gone = [], []
        for w, files, hits in words:
            if not files or len(w.encode("utf-16-le")) > 56: continue
            now = sum(n for _, n in hits)
            if hits[0][0] > step and now: came.append([w, now, files])
            if hits[0][0] <= step < hits[-1][0] and not now: gone.append([w, -hits[-1][1], files])
        order = lambda x: (-x[2], -x[1], key(x[0]))
        out.append([step, name, sorted(came, key=order)[:18], len(came), sorted(gone, key=order)[:18], len(gone), *beside])
    return out

def make(page, folder, block=24 << 10, room=ROOM):
    head, words, steps, last = read_page(page)
    files, data = [], []
    def store(letter, blocks, most):
        """Blocks behind each other. A new file begins when the next block would make it larger than `most`."""
        places, now = [], b""
        def end():
            if now: files.append(letter + "-" + hashlib.sha256(now).hexdigest()[:16]); data.append(now)
        for b in blocks:
            if now and len(now) + len(b) > most: end(); now = b""
            places.append([len(files), len(now), len(b)]); now += b
        end()
        return places
    def cut(items, size):
        part, n = [], 0
        for x in items:
            part.append(x); n += size(x)
            if n > block: yield part; part, n = [], 0
        if part: yield part
    every = [w for b in words for w in words_of(b)]
    parts = list(cut([(k, rest) for k, rest, _, _ in every], lambda x: len(x[0]) // 2 + len(x[1]) + 2))
    text = lambda k: k.decode("utf-8")
    step_blocks = store("s", [squeeze(b) for b in steps], 1 << 20)
    word_blocks = [[text(p[0][0]), *place] for p, place in zip(parts, store("w", [squeeze(block_of(p)) for p in parts], room))]
    names = sorted(set(last["still"]) | set(last["last"]), key=key)
    parts = list(cut(names, lambda w: len(json.dumps([last["still"].get(w), last["last"].get(w)], ensure_ascii=False))))
    raw = [json.dumps({k: {w: last[k][w] for w in p if w in last[k]} for k in ("still", "last")}, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c") for p in parts]
    last_blocks = [[text(key(p[0])), *place] for p, place in zip(parts, store("l", [squeeze(r.encode()) for r in raw], room))]
    del head["last_block"]
    head.update(parts=True, files=files, word_blocks=word_blocks, step_blocks=step_blocks, last_blocks=last_blocks,
                since=since(head["tags"], [(text(k[k.index(b"\0") + 1:]), f, h) for k, _, f, h in every]))
    os.makedirs(folder)
    for name, b in zip(files, data): open(os.path.join(folder, name + ".bin"), "wb").write(b)
    open(os.path.join(folder, "head.json"), "w", encoding="utf-8").write(json.dumps(head, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c") + "\n")
    print("%d words in %d blocks, %d files" % (len(every), len(word_blocks), len(files)))

def compare(page, folder):
    """Word by word, never all of them at once: Linux has millions, and their changes need more memory than a computer has."""
    one, parts = read_page(page), read_parts(folder); bad = []
    def same(what, a, b):
        if a != b and what not in bad: bad.append(what)
    signs, sizes, last, count = [x[0].encode() for x in parts[0]["word_blocks"]], [], b"", 0
    if signs != sorted(signs): bad.append("the order of the blocks")
    def of_parts():
        """The words of the parts. On the way: does the sign of each block stand between its neighbours, and how large is it?"""
        nonlocal last
        for sign, b in zip(signs, parts[1]):
            size = 0
            for k, (key_, rest, _, _) in enumerate(words_of(b, False)):
                if k == 0: same("the sign of a block", last < sign <= key_, True)
                same("the order of the words", last < key_, True)
                sizes.append(size) if k and size > 24 << 10 else None
                size += len(key_) // 2 + len(rest) + 2; last = key_
                yield key_, rest
    theirs, news, oldest = of_parts(), [], min([t[0] for t in one[0]["tags"][-12:]], default=0)
    for k, rest, files, hits in (w for b in one[1] for w in words_of(b)):
        same("the words", next(theirs, None), (k, rest)); count += 1
        name = k[k.index(b"\0") + 1:].decode()
        # Only a word that came or went since the oldest of these versions plays a part there.
        if files and hits[-1][0] > oldest and (hits[0][0] > oldest or not sum(n for _, n in hits)): news.append((name, files, hits))
    same("the words", next(theirs, None), None); same("the number of the words", count, one[0]["words"])
    same("the steps", b"".join(one[2]), b"".join(parts[2]))
    same("the last lines and what still stands", one[3], parts[3])
    for k in one[0]:
        if k not in ("word_blocks", "step_blocks", "last_block"): same("head: " + k, one[0][k], parts[0].get(k))
    keys, last = [x[0].encode() for x in parts[0]["last_blocks"]], b""
    for sign, x in zip(keys, parts[0]["last_blocks"]):
        mine = sorted(key(w) for part in parts[4](x).values() for w in part)
        same("the sign of a block of last lines", last < sign <= mine[0], True); last = mine[-1]
    same("what came and went since a version", since(one[0]["tags"], news, len(parts[0]["since"])), parts[0]["since"])
    on_disk = {f for f in os.listdir(folder) if f.endswith(".bin")}
    same("the files", {f + ".bin" for f in parts[0]["files"]}, on_disk)
    # The blocks of the parts are cut at 24 KB, so that the first picture of a large project comes soon on a phone network.
    # The sizes are guessed as page.rs does it; the last word may go beyond.
    if sizes: bad.append("too large before squeezing: a block of words")
    limit = {"s": 1 << 20, "w": ROOM, "l": ROOM}
    for f in on_disk:
        blocks = sum(1 for k in ("word_blocks", "step_blocks", "last_blocks") for x in parts[0][k] if parts[0]["files"][x[-3]] + ".bin" == f) if os.path.getsize(os.path.join(folder, f)) > limit[f[0]] else 0
        if blocks > 1: bad.append("too large: " + f)
    print("%d words, %d steps, %d words with lines or places: %s" % (count, one[0]["steps"], len(one[3]["last"]) + len(one[3]["still"]), "different: " + ", ".join(bad) if bad else "all the same"))
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    a = sys.argv[1:]; size = {}
    for name in ("--block", "--file"):
        if name in a: k = a.index(name); size[name] = int(a[k + 1]); del a[k:k + 2]
    if len(a) != 3 or a[0] not in ("make", "compare"): sys.exit(__doc__)
    if a[0] == "make": make(a[1], a[2], size.get("--block", 24 << 10), size.get("--file", ROOM))
    else: compare(a[1], a[2])
