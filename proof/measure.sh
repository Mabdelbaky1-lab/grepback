#!/bin/bash
# Fetches the whole history of a project, makes the list, and measures and checks it.
#   proof/measure.sh NAME ADDRESS STEPS WORD WORD WORD
# STEPS: how many commits chosen by chance are compared with git. With g before the number only the three words are compared (git grep). - compares nothing.
# QUICK=1 leaves out the times of git. Engine and check may take LIMIT KB of memory, so that the computer survives. git is not limited: it maps whole packs.
# It prints numbers and ends with a line "PROJECT NAME ok" or "PROJECT NAME bad: reason". Its exit code is always 0.
name=$1 address=$2 steps=$3; shift 3
here=$(cd "$(dirname "$0")/.." && pwd); work=${WORK:-$here/target/measure}; mkdir -p "$work"
repo=$work/$name.git; engine=${ENGINE:-$here/target/release/grepback}; bad=
now() { python3 -c 'import time; print(time.time())'; }
since() { python3 -c "import time; print('%.2f s' % (time.time() - $1))"; }
# Seconds until everything must be finished (DEADLINE, seconds since 1970), but at most so many.
rest() { local r=$(( ${DEADLINE:-9999999999} - $(date +%s) )); [ $r -gt "$1" ] && r=$1; [ $r -lt 1 ] && r=1; echo $r; }
limit() { local s; s=$(rest "$1"); shift; if command -v timeout > /dev/null; then timeout "$s" "$@"; else "$@"; fi; }
# Time and the most memory of one run. Linux and macOS spell it differently.
run() {
  local log=$work/time.txt
  [ -n "$LIMIT" ] && ulimit -v "$LIMIT"
  if [ "$(uname)" = Linux ]; then /usr/bin/time -f '%e s, %U s of processors, %M KB of memory' -o "$log" timeout "$(rest 900)" "$@" > "$work/out.txt" 2> "$work/err.txt"; code=$?; tail -1 "$log"
  else /usr/bin/time -l "$@" > "$work/out.txt" 2> "$log"; code=$?; awk '/real/ {t=$1; u=$3} /maximum resident/ {m=$1/1024} END {printf "%s s, %s s of processors, %d KB of memory\n", t, u, m}' "$log"; fi
  return $code
}
echo "===== $name"
t=$(now); limit "${CLONE:-1500}" git clone -q --bare --single-branch "$address" "$repo" || bad="no clone"
if [ -z "$bad" ]; then
  echo "clone: $(since "$t"), pack: $(du -sk "$repo/objects/pack" | cut -f1) KB, tip $(git -C "$repo" rev-parse HEAD)"
  echo "commits: $(git -C "$repo" rev-list --count HEAD), on the main line: $(git -C "$repo" rev-list --count --first-parent HEAD), objects: $(git -C "$repo" count-objects -v | sed -n 's/in-pack: //p')"
  for k in $(seq "${RUNS:-3}"); do echo "list, all processors: $(run "$engine" -C "$repo" --list --fresh)" || bad="list"; [ -s "$work/err.txt" ] && cat "$work/err.txt"; done
  cat "$work/out.txt"
  "$engine" -C "$repo" --list > /dev/null || bad="no list"
  [ -n "$ONE" ] && { echo "list, one processor: $(run "$engine" -C "$repo" --list --fresh --threads 1)"; sed -n 4p "$work/out.txt"; }
fi
if [ -z "$bad" ]; then
  for k in 1 2 3; do echo "one question ($1): $(run "$engine" -C "$repo" --json "$1")"; done
  echo "a part of names ($1): $(run "$engine" -C "$repo" --json --part "$1")"
  echo "a piece of text ($1 ): $(run "$engine" -C "$repo" --json "$1 ")"
  echo "new in a year: $(run "$engine" -C "$repo" --new 1y)"; sed -n 1p "$work/out.txt"
  echo "page: $(run "$engine" -C "$repo" --page "$work/$name.page")"; cat "$work/out.txt"
  python3 -I - "$work/$name.page" <<'P'
import json, struct, sys
b = open(sys.argv[1], "rb").read(); h = json.loads(b[20:20 + struct.unpack("<I", b[16:20])[0]])
print("page: %d words, min_peak %d, head %d bytes" % (h["words"], h["min_peak"], len(json.dumps(h))))
P
  [ -z "$QUICK" ] && for w in "$@"; do
    # The same question for git: the main line, merges compared with their first parent. Limits stop very long ones.
    t=$(now); limit "${LOG:-600}" git -C "$repo" log --first-parent -m --no-renames --format=%H -S"$w" > "$work/log.txt"; code=$?
    [ $code = 0 ] || [ $code = 124 ] || echo "git failed with $code, the next time is worth nothing"
    echo "git log -S$w on the main line: $(since "$t")$([ $code = 124 ] && echo ', stopped by the limit'), $(grep -c . "$work/log.txt") commits"
    "$engine" -C "$repo" --points 1 "$w" | grep -A2 "^  $w \(was\|came\)"
  done
  if [ -n "$PLAIN" ]; then t=$(now); limit "${LOG:-600}" git -C "$repo" log --format=%H -S"$1" > /dev/null; code=$?; echo "git log -S$1 with all branches: $(since "$t")$([ $code = 124 ] && echo ', stopped by the limit')"; fi
  t=$(now)
  if [ "$steps" = - ]; then echo "(not compared with git in this run)"
  elif [ "${steps#g}" != "$steps" ]; then limit "${CHECK:-1200}" python3 -I "$here/proof/against_git.py" "$engine" "$repo" --steps "${steps#g}" --grep "$@" --seconds "$(rest $((${CHECK:-1200} - 60)))" || bad="the counts differ from git"
  else limit "${CHECK:-1200}" python3 -I "$here/proof/against_git.py" "$engine" "$repo" --steps "$steps" --words "${WORDS:-100}" --regex "${REGEX:-10}" --seconds "$((${CHECK:-1200} * 2 / 5))" || bad="the counts differ from git, or no time was left"; fi
  echo "check: $(since "$t")"
  [ -x "$here/target/release/examples/ways" ] && limit 900 "$here/target/release/examples/ways" "$repo" "$(getconf _NPROCESSORS_ONLN)" HEAD "${ROUNDS:-3}"
fi
[ -n "$KEEP" ] || rm -rf "$repo"
echo "load: $(uptime | sed 's/.*load/load/')"
if [ -z "$bad" ]; then echo "PROJECT $name ok"; else echo "PROJECT $name bad: $bad"; fi
exit 0
