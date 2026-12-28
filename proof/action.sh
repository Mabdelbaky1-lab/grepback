#!/bin/bash
# bash proof/action.sh GREPBACK : tries the action (action/run.sh) with small repositories, as GitHub would start it, but with files
# in place of its pages. It ends with 1 when an answer is not as it should be.
set -u
gb="$1"; root="$(cd "$(dirname "$0")/.." && pwd)"; w="$root/lab/action"; rm -rf "$w"; mkdir -p "$w/temp"; bad=0 looks=0
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME="Sara Example" GIT_AUTHOR_EMAIL=sara@example.org GIT_COMMITTER_NAME="Omar Sample" GIT_COMMITTER_EMAIL=omar@example.org
day=1; save() { git add -A; day=$((day + 1)); GIT_AUTHOR_DATE="2026-10-$(printf %02d $day)T10:00:00Z" GIT_COMMITTER_DATE="2026-10-$(printf %02d $day)T10:00:00Z" git commit -q -m "$1"; }
# A project with an old name (2 left), a folder that is not counted, a branch that adds one, and a branch that takes one away.
git init -q -b main "$w/project"; cd "$w/project"; mkdir -p src vendor .github/workflows
printf 'oldName(1)\noldName(2)\noldName(3)\n' > src/a.py; echo 'oldName oldName' > vendor/copy.py; echo 'a quiet file' > README
printf 'on: pull_request\njobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v7\n      - uses: someone/grepback@v1\n        with: { words: README, base: main }\n' > .github/workflows/check.yml
save one; printf 'newName(1)\noldName(2)\noldName(3)\n' > src/a.py; save two
git checkout -q -b more; printf 'newName(1)\noldName(2)\noldName(3)\n::error::oldName <b>\n' > src/a.py; save three
git checkout -q main; git checkout -q -b less; printf 'newName(1)\nnewName(2)\noldName(3)\n' > src/a.py; save four
git checkout -q main; git checkout -q -b hidden; echo 'oldName oldName oldName' > vendor/copy.py; save five; git checkout -q main
run() { # NAME CODE FOLDER [VARIABLE=VALUE ...]
  name="$1" want="$2"; cd "$3" || exit 2; shift 3; : > "$w/out"; : > "$w/summary"
  env GITHUB_OUTPUT="$w/out" GITHUB_STEP_SUMMARY="$w/summary" RUNNER_TEMP="$w/temp" GITHUB_REPOSITORY=sara/project GITHUB_WORKFLOW_REF=sara/project/.github/workflows/check.yml@refs/heads/main \
    GREPBACK_PROGRAM="$gb" GREPBACK_WORDS=oldName "$@" bash "$root/action/run.sh" > "$w/log" 2>&1; got=$?
  is "it ends with $want" [ "$got" = "$want" ]
}
is() { local what="$1"; shift; looks=$((looks + 1)); if "$@"; then echo "ok     $name: $what"; else echo "WRONG  $name: $what"; cat "$w/log"; bad=$((bad + 1)); fi; }
log() { is "says: $1" grep -qF -- "$1" "$w/log"; }
not() { is "does not say: $1" no "$1" "$w/log"; }; no() { ! grep -qF -- "$1" "$2"; }
out() { is "the output is ok=$1" [ "$(cat "$w/out")" = "${1:+ok=$1}" ]; }
page() { is "the summary says: $1" grep -qF -- "$1" "$w/summary"; }
switch() { git -C "$w/project" checkout -q "$1"; }
P="$w/project"

run "allowed number kept" 0 "$P" GREPBACK_AT_MOST=2; log "ok    oldName: 2 now, 2 allowed"; out true; page "not more than allowed"; not "::error"; log "2 times more in files that are not counted"
run "allowed number exceeded" 1 "$P" GREPBACK_AT_MOST=1; log "::error title=Grepback::oldName: 2 now, 1 allowed"; out false; page "MORE  oldName: 2 now, 1 allowed"
run "several words, one of them too often" 1 "$P" GREPBACK_WORDS=$'newName\r\n\n   oldName  \nnever' GREPBACK_AT_MOST=1; log "ok    newName: 1 now"; log "MORE  oldName: 2 now"; log "ok    never: 0 now"
run "a word only in files that are not counted" 0 "$P" GREPBACK_WORDS=copy GREPBACK_AT_MOST=0; out true
run "the file of the build names the word itself, and is not counted" 0 "$P" GREPBACK_WORDS=README GREPBACK_AT_MOST=0; log "README: 0 now, 0 allowed"; log "Left out on purpose: files below .github/workflows/check.yml"
run "another file of the build is counted" 1 "$P" GREPBACK_WORDS=README GREPBACK_AT_MOST=0 GITHUB_WORKFLOW_REF=sara/project/.github/workflows/other.yml@refs/heads/main; log "README: 1 now, 0 allowed"
run "any case" 1 "$P" GREPBACK_WORDS=OLDNAME GREPBACK_AT_MOST=1 GREPBACK_COMPARE=any-case; log "OLDNAME: 2 now"
run "a part" 1 "$P" GREPBACK_WORDS=Name GREPBACK_AT_MOST=2 GREPBACK_COMPARE=part; log "Name: 3 now"
switch more; run "one more than the base branch" 1 "$P" GREPBACK_BASE=main; out false; log "oldName: 3 now, 2 allowed"; log "file=src/a.py,line=4::One more of it here: oldName"; page "::error::oldName &lt;b&gt;"
is "a line of the project is no command for GitHub" bash -c 'awk "/^::stop-commands::/{off=1;t=\"::\" substr(\$0,18) \"::\";next} \$0==t{off=0;next} !off && /::error::oldName/{bad=1} END{exit bad}" "$0"' "$w/log"
switch less; run "less than the base branch" 0 "$P" GREPBACK_BASE=main; log "oldName: 1 now, 2 allowed"; out true
switch hidden; run "more only in files that are not counted" 0 "$P" GREPBACK_BASE=main; log "2 now, 2 allowed"; log "in files that are not counted, for example in vendor/copy.py"; page "not counted"
switch main; run "a tag or a commit as base" 0 "$P" GREPBACK_BASE=main~1; log "2 now, 3 allowed"

# As actions/checkout does it: no branch of its own for the base, only origin/main.
switch more; git clone -q "file://$P" "$w/whole"; git -C "$w/whole" checkout -q --detach; git -C "$w/whole" branch -q -D more
run "the base is only there as origin/main" 1 "$w/whole" GREPBACK_BASE=main; log "3 now, 2 allowed"
git clone -q --depth 1 "file://$P" "$w/cut"
run "a cut copy, base" 2 "$w/cut" GREPBACK_BASE=main; out ""; log "file=.github/workflows/check.yml,line=6::"; log "In .github/workflows/check.yml, line 6, give the step with actions/checkout these two lines:%0A  with:%0A    fetch-depth: 0"; page "fetch-depth: 0"; not "MORE"
printf '      - uses: actions/checkout@v7\n        with:\n          fetch-depth: 5 # quick\n' > "$w/cut/.github/workflows/check.yml"
run "a cut copy with a depth" 2 "$w/cut" GREPBACK_BASE=main; log "line=3::"; log "Change line 3 of .github/workflows/check.yml to: fetch-depth: 0"
run "a cut copy, and the workflow is not there" 2 "$w/cut" GREPBACK_BASE=main GITHUB_WORKFLOW_REF=; log "Give the step with actions/checkout these two lines"
run "a cut copy is enough for a number" 1 "$w/cut" GREPBACK_AT_MOST=2; log "3 now, 2 allowed"
switch main; mkdir -p "$w/above"; cp -R "$P" "$w/above/part"
run "a project in a folder" 0 "$w/above" GREPBACK_AT_MOST=2 GREPBACK_FOLDER=part; out true
run "a base that is not there" 2 "$P" GREPBACK_BASE=nope; log "no branch, tag or commit named 'nope'"; not "fetch-depth"

run "neither number nor base" 2 "$P"; log "github.base_ref"
run "both" 2 "$P" GREPBACK_AT_MOST=1 GREPBACK_BASE=main; log "not both"
run "no number" 2 "$P" GREPBACK_AT_MOST=few; log "must be a number"
run "no word" 2 "$P" GREPBACK_AT_MOST=1 GREPBACK_WORDS=" "; log "words is empty"
run "no such way to compare" 2 "$P" GREPBACK_AT_MOST=1 GREPBACK_COMPARE=fuzzy; log "any-case"
run "no such folder" 2 "$P" GREPBACK_AT_MOST=1 GREPBACK_FOLDER=nowhere; log "actions/checkout"
run "no project" 2 "$w/temp" GREPBACK_AT_MOST=1 GREPBACK_FOLDER=/; log "no git repository"
rm -f "$w/trap"
run "words that look like commands" 0 "$P" GREPBACK_AT_MOST=0 GREPBACK_WORDS='$(touch ../trap)
`touch ../trap`
"; touch ../trap; "
--forget
%0A::error::x'; is "nothing was run" [ ! -e "$w/trap" ]

# The program from a release: a folder in place of GitHub. The action is a copy without the checksums of the true release (action/sums.txt):
# with them it would refuse these invented programs, and rightly so.
real="$root"; bare="$w/bare"; mkdir -p "$bare/action"; cp "$root/Cargo.toml" "$bare/"; cp "$root/action/run.sh" "$root/action/unpack.sh" "$bare/action/"; root="$bare"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"; rel="$w/release"; mkdir -p "$rel/grepback-$version"; cp "$gb" "$rel/grepback-$version/grepback"
file=grepback-$version-aarch64-apple-darwin.tar.gz; tar -czf "$rel/$file" -C "$rel" "grepback-$version"; (cd "$rel" && zip -qr "grepback-$version-x86_64-pc-windows-msvc.zip" "grepback-$version" && shasum -a 256 *.tar.gz *.zip > SHA256SUMS)
ready="GREPBACK_PROGRAM= GREPBACK_AT_MOST=2 GREPBACK_FROM=file://$rel GREPBACK_WAIT=0 RUNNER_OS=macOS RUNNER_ARCH=ARM64"
run "the program of a release" 0 "$P" $ready; log "2 now, 2 allowed"
run "the program of a release, zip" 0 "$P" $ready RUNNER_OS=Windows RUNNER_ARCH=X64; log "2 now, 2 allowed"
run "no program for this system" 2 "$P" $ready RUNNER_OS=Plan9; log "no ready program for Plan9"
run "no release" 2 "$P" $ready GREPBACK_FROM=file://$rel/none; log "could not be fetched"
echo x >> "$rel/$file"; run "another file than the one of the list" 2 "$P" $ready; log "The checksum of $file is wrong, so it is not run"
sed -i.old "/$file/d" "$rel/SHA256SUMS"; run "a file that the list does not name" 2 "$P" $ready; log "does not name $file"
root="$real"
# After a release its checksums are laid into the action itself. Then the list beside the programs is not asked any more.
again="$w/own"; mkdir -p "$again/tools" "$again/action"; cp "$root/Cargo.toml" "$again/"; cp "$root/tools/take-sums.sh" "$again/tools/"; cp "$root/action/run.sh" "$root/action/unpack.sh" "$again/action/"
name="the sums of a release"; GREPBACK_FROM=file://$rel bash "$again/tools/take-sums.sh" > "$w/log" 2>&1; is "a list without all five programs is refused" [ $? = 1 -a ! -e "$again/action/sums.txt" ]
for t in x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do cp "$gb" "$rel/grepback-$version-$t.tar.gz"; done; tar -czf "$rel/$file" -C "$rel" "grepback-$version"; (cd "$rel" && shasum -a 256 *.tar.gz *.zip > SHA256SUMS)
GREPBACK_FROM=file://$rel bash "$again/tools/take-sums.sh" > "$w/log" 2>&1; is "the list of five is taken" [ $? = 0 -a -s "$again/action/sums.txt" ]
rm "$rel/SHA256SUMS"; root="$again"; run "the sums that lie in the action" 0 "$P" $ready; log "2 now, 2 allowed"
echo x >> "$rel/$file"; run "a program that was changed after the release" 2 "$P" $ready; log "is wrong, so it is not run"; root="$real"
is "nothing is left in the folder for the time between" [ -z "$(ls "$w/temp")" ]
rm -rf "$w"; echo "$looks looks, $([ $bad = 0 ] && echo all right || echo "$bad wrong")"; exit $((bad > 0))
