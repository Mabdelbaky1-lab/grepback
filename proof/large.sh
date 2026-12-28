#!/bin/bash
# Time and memory on a large invented history: bash proof/large.sh CHANGES [COPIES]     (120000 4: 120,000 changes, 2,100 files)
# It prints numbers and judges nothing. The history lies in lab/large.git and is deleted at the end, unless KEEP=1.
. "$(dirname "$0")/env.sh"
repo=lab/large.git; [ -d $repo ] || python3 -I proof/invent.py $repo "$1" "${2:-1}" || exit 1
one() { # name, command: seconds and the most memory (macOS)
  local name=$1; shift
  /usr/bin/time -l "$@" > lab/out.txt 2> lab/time.txt; [ $? -le 1 ] || { cat lab/time.txt; exit 1; } # 1: the word was never there
  awk -v n="$name" '/ real/ {t=$1; u=$3} /peak memory footprint/ {m=$1/1048576} END {printf "%-46s %7.2f s, %7.2f s of processors, %5d MB\n", n, t, u, m}' lab/time.txt
}
echo "$(du -sm $repo/objects | cut -f1) MB, $(git -C $repo count-objects -v | sed -n 's/in-pack: //p') objects, load $(uptime | sed 's/.*averages*: //')"
for t in 10 2 1; do one "all words, threads: $t" "$gb" -C $repo --list --fresh --threads $t; done
one "one question, list ready" "$gb" -C $repo urlopen
one "why" "$gb" -C $repo urlopen --why
one "a piece of text" "$gb" -C $repo "raise ValueError("
one "a word that was never there" "$gb" -C $repo zebrazebra
for t in 10 2; do rm -rf lab/both; one "page, twice: as one file and in parts, threads: $t" target/release/examples/pages $repo lab/both --threads $t; cat lab/out.txt | grep -v '^  '; done
for f in s w l; do ls -l lab/both/parts/$f-*.bin 2> /dev/null | awk -v f=$f '{n++; s+=$5; if ($5>m) m=$5} END {if (n) printf "parts %s: %d files, %d KB, the largest %d KB\n", f, n, s/1024, m/1024}'; done
echo "head.json: $(wc -c < lab/both/parts/head.json) bytes, squeezed $(gzip -9 < lab/both/parts/head.json | wc -c) bytes"
python3 -I tools/parts.py compare lab/both/one.page lab/both/parts
echo "list on the disk: $("$gb" -C $repo --list | grep -i MB | head -1)"
rm -rf lab/both; [ -n "$KEEP" ] || rm -rf $repo
