#!/usr/bin/env python3
"""Writes crates/core/src/letters.rs: which characters outside ASCII belong to a word.
Letters, marks and numbers do (Unicode categories L, M, N), and the joiner that Persian uses inside words.
The table is frozen, so a list made today and a list made next year count the same."""
import sys, unicodedata as u

def ranges(test):
    out, start = [], None
    for c in range(0x80, 0x110001):
        ok = c < 0x110000 and test(c)
        if ok and start is None: start = c
        if not ok and start is not None: out.append((start, c - 1)); start = None
    return out
# Scripts that write without spaces between words. Every character and every pair of neighbours is a word there.
TIGHT = [(0x0E00, 0x0EFF, "Thai, Lao"), (0x1000, 0x109F, "Burmese"), (0x1780, 0x17FF, "Khmer"),
         (0x3005, 0x3007, "Han"), (0x3040, 0x30FF, "Hiragana, Katakana"), (0x31F0, 0x31FF, "Katakana"),
         (0x3400, 0x4DBF, "Han"), (0x4E00, 0x9FFF, "Han"), (0xF900, 0xFAFF, "Han"), (0xFF66, 0xFF9F, "Katakana"),
         (0x20000, 0x3FFFF, "Han")]
# Marks that only dress a picture sign (variation selectors, keycaps) would make words without a letter.
DRESS = [(0x20D0, 0x20FF), (0xFE00, 0xFE0F), (0xE0100, 0xE01EF)]
def word(c): return c == 0x200C or u.category(chr(c))[0] in "LMN" and not any(a <= c <= b for a, b in DRESS)
# Blocks of Han characters that are not given out yet count as letters, so that new characters work.
r = ranges(lambda c: word(c) or any(a <= c <= b for a, b, n in TIGHT if n == "Han" and c > 0x3100))
lines = ["//! Made by tools/make_letters.py from Unicode %s. Do not edit." % u.unidata_version, "",
         "/// First and last character of every range outside ASCII that belongs to words.", "#[rustfmt::skip]",
         "pub static WORD: [(u32, u32); %d] = [" % len(r)]
row = "   "
for a, b in r:
    item = " (0x%X, 0x%X)," % (a, b)
    if len(row) + len(item) > 118: lines.append(row); row = "   "
    row += item
lines += [row, "];", "", "/// Scripts that write without spaces between words.", "#[rustfmt::skip]",
          "pub static TIGHT: [(u32, u32); %d] = [" % len(TIGHT)]
lines += ["    (0x%X, 0x%X), // %s" % t for t in TIGHT] + ["];", ""]
# Letters that can be written in two ways: as one sign, or as a letter and a mark.
pairs = [(c, u.decomposition(chr(c)).split()) for a, b in ((0xC0, 0x24F), (0x386, 0x4FF), (0x622, 0x6D3), (0x1E00, 0x1EFF)) for c in range(a, b + 1)]
pairs = [(c, d) for c, d in pairs if len(d) == 2 and d[0][0] != "<"]
lines += ["/// A letter with a mark in one sign, and the same in two signs.", "#[rustfmt::skip]", "pub static PAIRS: [(u32, u32, u32); %d] = [" % len(pairs)]
row = "   "
for c, (a, b) in pairs:
    item = " (0x%X, 0x%X, 0x%X)," % (c, int(a, 16), int(b, 16))
    if len(row) + len(item) > 118: lines.append(row); row = "   "
    row += item
lines += [row, "];", ""]
open(sys.argv[1], "w").write("\n".join(lines))
print(len(r), "ranges")
