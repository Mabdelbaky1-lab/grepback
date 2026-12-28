#!/bin/bash
# How large is the page of a project in parts, and how long does each part of the work take?
#   proof/sizes.sh NAME LEAST [LEAST ...]        NAME stands in site/projects.json. LEAST: words that were there so often at the same time
# WORDS="..." prints what the page knows about these words. OUT is a folder for the heads. It always ends with 0; the last line says how it went.
export XDG_CACHE_HOME="${XDG_CACHE_HOME:-$(cd "$(dirname "$0")/.." && pwd)/lab/cache}"
name=$1; shift; here=$(cd "$(dirname "$0")/.." && pwd); work=${WORK:-$here/lab/sizes}; out=${OUT:-$work/out}; gb=$here/target/release/grepback; bad=
mkdir -p "$work" "$out"; repo=$work/$name.git
say() { node -e 'const p=JSON.parse(require("fs").readFileSync(process.argv[1])).projects.find(p=>p.name===process.argv[2]);process.argv[3]==="url"?console.log(p.url):p.not.forEach(x=>console.log(x))' "$here/site/projects.json" "$name" "$1"; }
not=(); while IFS= read -r x; do [ -n "$x" ] && not+=(--not "$x"); done < <(say not)
t=$SECONDS
[ -d "$repo" ] || { git clone -q --bare --single-branch "$(say url)" "$repo" && git -C "$repo" fetch -q --tags "$(say url)"; } || bad="no clone"
echo "fetched in $((SECONDS - t)) s, $(du -sk "$repo" | cut -f1) KB"; df -h "$work" | tail -1
time "$gb" -C "$repo" --list "${not[@]}" || bad="no list"
"$gb" -C "$repo" --left-out "${not[@]}" > "$out/$name-left.txt"
for least in "$@"; do
  [ -z "$bad" ] || break
  rm -rf "$work/page"; t=$SECONDS
  GREPBACK_TIMES=1 "$gb" -C "$repo" --page "$work/page/" "${not[@]}" --public --licence x --least "$least" --most 900000000 || bad="no page"
  echo "least $least: $((SECONDS - t)) s"
  node - "$work/page" <<'J'
const fs = require("fs"), zlib = require("zlib"), dir = process.argv[2], text = fs.readFileSync(dir + "/head.json"), h = JSON.parse(text), of = {};
for (const f of fs.readdirSync(dir)) if (f.endsWith(".bin")) { const s = fs.statSync(dir + "/" + f).size, k = of[f[0]] ||= [0, 0, 0]; k[0]++; k[1] += s; k[2] = Math.max(k[2], s) }
console.log(`${h.words} words, min_peak ${h.min_peak}, ${h.hidden_keys} hidden, ${h.steps} steps, ${h.word_blocks.length} blocks, head ${text.length} bytes, squeezed ${zlib.gzipSync(text).length}`);
console.log("files, bytes, largest:", JSON.stringify(of));
console.log("parts of the head, squeezed:", JSON.stringify(Object.fromEntries(Object.entries(h).map(([k, v]) => [k, zlib.gzipSync(JSON.stringify(v)).length]).filter(x => x[1] > 500))));
J
  gzip -9c "$work/page/head.json" > "$out/$name-head-$least.json.gz"
done
[ -z "$WORDS" ] || [ -n "$bad" ] || node "$here/site/facts.mjs" "$work/page" $WORDS > "$out/$name-facts.txt" || bad="no facts"
df -h "$work" | tail -1
if [ -z "$bad" ]; then echo "PROJECT $name ok"; else echo "PROJECT $name bad: $bad"; fi
