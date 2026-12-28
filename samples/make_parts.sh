#!/bin/bash
# bash samples/make_parts.sh GREPBACK : makes samples/parts and samples/awake.page again, always the same.
# The invented project is "awake" of proof/small_pages.sh (an old name that goes steadily, so there is a careful date) with
# more words, two versions, a branch and a folder that is not counted. The blocks are cut much smaller than in a real page,
# so that a small sample has several files.
set -e
gb="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; here="$(cd "$(dirname "$0")" && pwd)"; work="$here/../lab/awake"
rm -rf "$work" "$here/parts"; mkdir -p "$work/vendor"; cd "$work"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME="Sara Example" GIT_AUTHOR_EMAIL=sara@example.org GIT_COMMITTER_NAME="Omar Sample" GIT_COMMITTER_EMAIL=omar@example.org
save() { git add -A; GIT_AUTHOR_DATE="$1" GIT_COMMITTER_DATE="$1" git commit -q -m "$2"; }
git init -q -b main .; echo "oldName and libfoo" > vendor/copy.c
one=(harbour lamp tide buoy signal night كلمة) two=(List Driver Table Mode _code _name Number Menu Light Watch) three=(One Two Three Four Five)
for n in $(seq 1 24); do
  { for k in $(seq $((60 - 2 * n))); do echo "call oldName()"; done; echo "call newName()"; } > main.js
  { for k in $(seq $((2 * n))); do echo "call newName()"; done; } > more.js
  # 350 names. Each comes in one month; every third goes again, some months later.
  k=0; for a in "${one[@]}"; do for b in "${two[@]}"; do for c in "${three[@]}"; do k=$((k + 1)); from=$((k * 7 % 24 + 1)); to=$((k % 3 ? 99 : from + 5))
    [ "$n" -ge $from ] && [ "$n" -lt $to ] && echo "$a$b$c = $k"; done; done; done > names.js || true
  day="$(printf '%d-%02d-01T10:00:00Z' $((2025 + (n - 1) / 12)) $(((n - 1) % 12 + 1)))"
  save "$day" "Month $n: two old names less"
  case $n in 6) git tag v1.0;; 18) git tag v2.0;; esac
  if [ "$n" = 12 ]; then git checkout -q -b side; echo "tried onlyHere" > side.js; save 2025-12-02T10:00:00Z "Try another way"; rm side.js; echo note > note.txt; save 2025-12-03T10:00:00Z "It was too slow"; git checkout -q main; GIT_AUTHOR_DATE=2025-12-04T10:00:00Z GIT_COMMITTER_DATE=2025-12-04T10:00:00Z git merge -q --no-ff -m "Merge side" side; fi
done
"$gb" --page "$here/awake.page" oldName newName --title awake --url https://example.org/awake > /dev/null
python3 -I "$here/../tools/parts.py" make "$here/awake.page" "$here/parts" --block 2000 --file 3500
python3 -I "$here/../tools/parts.py" compare "$here/awake.page" "$here/parts"
rm -rf "$work"
