#!/bin/bash
# bash proof/fetch.sh GREPBACK : the way of the action from a release to its answer, on this system and with the tools that this system has:
# fetch, compare the checksum, unpack, start. A folder stands in for the release. proof/action.sh tries many more cases, but with a Mac's tools.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"; gb="$1"; [ -f "$gb" ] || gb="$gb.exe"; gb="$(cd "$(dirname "$gb")" && pwd)/$(basename "$gb")"
w="$root/lab/fetch"; rm -rf "$w"; mkdir -p "$w/release" "$w/temp" "$w/pack" "$w/project"
at="$w/release"; if command -v cygpath > /dev/null; then at="/$(cygpath -m "$at")"; fi # file:///D:/a/...
# A copy of the action without the checksums of the true release: the file here is packed just now, and with them it would be refused.
mkdir -p "$w/own/action"; cp "$root/Cargo.toml" "$w/own/"; cp "$root/action/run.sh" "$root/action/unpack.sh" "$w/own/action/"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null; cd "$w/project"
git init -q -b main; printf 'oldName(1)\noldName(2)\n' > a.py; git add -A; git -c user.name="Sara Example" -c user.email=sara@example.org commit -q -m one
code=0
run() { # NUMBER
  code=0; env RUNNER_TEMP="$w/temp" GREPBACK_PROGRAM= GREPBACK_WORDS=oldName GREPBACK_AT_MOST="$1" GREPBACK_BASE= GREPBACK_FOLDER="$w/project" GREPBACK_FROM="file://$at" GREPBACK_WAIT=0 \
    GITHUB_WORKFLOW_REF= GITHUB_OUTPUT= GITHUB_STEP_SUMMARY= bash "$w/own/action/run.sh" > "$w/log" 2>&1 || code=$?
}
is() { if [ "$code" = "$1" ] && grep -qF -- "$2" "$w/log"; then echo "ok     $3"; else cat "$w/log"; echo "WRONG  $3 (it ended with $code)"; exit 1; fi; }
# The release is empty at first. The action says which file it looks for, and that is the one for this system.
run 2; is 2 "could not be fetched" "no release: a sentence, no answer"
name="$(sed -n 's/.*could not be fetched: .*\/\(grepback-[^ /]*\)$/\1/p' "$w/log" | tr -d '\r' | head -1)"; echo "       this system takes $name"
case "$name" in
  *.zip) cp "$gb" "$w/pack/grepback.exe"; cd "$w/pack"; if command -v 7z > /dev/null; then 7z a -bso0 "$w/release/new.zip" ./*; else zip -q "$w/release/new.zip" ./*; fi; mv "$w/release/new.zip" "$w/release/$name" ;;
  *.tar.gz) cp "$gb" "$w/pack/grepback"; tar -czf "$w/release/$name" -C "$w/pack" grepback ;;
  *) cat "$w/log"; echo "WRONG  it names no file"; exit 1 ;;
esac
cd "$w/release"; if command -v sha256sum > /dev/null; then sha256sum "$name"; else shasum -a 256 "$name"; fi | sed 's/ \*/  /' > SHA256SUMS
run 2; is 0 "2 now, 2 allowed" "fetched, compared, unpacked, started: not more than allowed"
run 1; is 1 "2 now, 1 allowed" "and one more than allowed"
echo x >> "$name"; run 2; is 2 "is wrong, so it is not run" "another file than the one of the list is not run"
[ -z "$(ls "$w/temp")" ] || { ls "$w/temp"; echo "WRONG  something is left in the folder for the time between"; exit 1; }
echo "all right"
