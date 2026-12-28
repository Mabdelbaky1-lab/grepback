#!/bin/bash
# What action.yml does. It reads GREPBACK_WORDS, _AT_MOST, _BASE, _COMPARE, _FOLDER and _PROGRAM, writes `ok` into $GITHUB_OUTPUT
# and the answer beside the build and into $GITHUB_STEP_SUMMARY. It ends as the program does: 0 yes, 1 there is more than
# allowed, 2 an error. Nothing that comes from the project is ever run or taken as a command. Tests: proof/action.sh
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
words="${GREPBACK_WORDS:-}" at_most="${GREPBACK_AT_MOST:-}" base="${GREPBACK_BASE:-}" folder="${GREPBACK_FOLDER:-.}"
# Git for Windows brings this bash, and its tools want /d/a, not D:\a.
if command -v cygpath > /dev/null && [ -n "${RUNNER_TEMP:-}" ]; then RUNNER_TEMP="$(cygpath -u "$RUNNER_TEMP")"; fi
temp="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/grepback.XXXXXX")" || exit 2
trap 'rm -rf "$temp"' EXIT

# A sentence beside the build. GitHub reads lines that begin with ::, so signs with a meaning are written in another way.
data() { local s="${1//'%'/%25}"; s="${s//$'\r'/%0D}"; printf '%s' "${s//$'\n'/%0A}"; }
value() { local s; s="$(data "$1")"; s="${s//:/%3A}"; printf '%s' "${s//,/%2C}"; }
beside() { # KIND TEXT [FILE LINE]
  printf '::%s title=Grepback%s::%s\n' "$1" "${3:+,file=$(value "$3"),line=$4}" "$(data "$2")"
}
html() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }
summary() { [ -z "${GITHUB_STEP_SUMMARY:-}" ] || cat >> "$GITHUB_STEP_SUMMARY"; }
fail() { beside error "$1"; printf '### Grepback could not answer\n\n<pre>%s</pre>\n' "$(printf '%s' "$1" | html)" | summary; exit 2; }

# ---- what was asked
[ -z "$at_most" ] || [ -z "$base" ] || fail "Write either at-most or base, not both."
if [ -z "$at_most$base" ]; then
  fail "Neither at-most nor base has a value. Write for example at-most: 8. When base is github.base_ref: it is empty outside of pull requests, so let this step run only there, with: if: github.event_name == 'pull_request'"
fi
case "$at_most" in *[!0-9]*) fail "at-most must be a number, not: $at_most" ;; esac
case "${GREPBACK_COMPARE:-exact}" in
  exact) how= ;; any-case) how=-i ;; part) how=-p ;; start) how=-s ;;
  *) fail "compare must be exact, any-case, part or start, not: $GREPBACK_COMPARE" ;;
esac
list=()
while IFS= read -r w || [ -n "$w" ]; do
  w="${w%$'\r'}"; w="${w#"${w%%[![:space:]]*}"}"; w="${w%"${w##*[![:space:]]}"}"
  [ -z "$w" ] || list[${#list[@]}]="$w"
done <<< "$words"
[ ${#list[@]} -gt 0 ] || fail "words is empty. Write one word in each line."
[ -d "$folder" ] || fail "There is no folder $folder. Does a step with actions/checkout stand before this one?"
# In a container the project can belong to another user. git is only asked for names here, it runs nothing of the project.
ask_git() { git -c safe.directory='*' -C "$folder" "$@" 2> /dev/null; }
where="$(ask_git rev-parse --git-common-dir)"
case "$where" in "" | /* | ?:*) ;; *) where="$folder/$where" ;; esac

# The file of the build that runs this check.
flow="${GITHUB_WORKFLOW_REF:-}"; flow="${flow%%@*}"; flow="${flow#"${GITHUB_REPOSITORY:-}"/}"; file="$folder/$flow"

# ---- the program
sum() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | sed 's/^\\*\([0-9a-f]*\).*/\1/'; }
# Three tries by hand: with --retry, curl 8.14 on a Mac ends with 0 although nothing came.
get() {
  local n
  for n in 1 2 3; do
    curl --fail --silent --show-error --location --proto-redir =https --connect-timeout 20 --max-time 180 -o "$2" "$1" && [ -s "$2" ] && return
    sleep "${GREPBACK_WAIT:-$((n * 2))}"
  done
  return 1
}
program="${GREPBACK_PROGRAM:-}"
if [ -z "$program" ]; then
  # The version of this action is the one of its own source. So an old action never takes a new program.
  told() { sed -n "s/^$1 = \"\\(.*\\)\"/\\1/p" "$here/Cargo.toml" | head -1; }
  version="$(told version)"
  from="${GREPBACK_FROM:-$(told repository)/releases/download/v$version}"
  case "${RUNNER_OS:-$(uname -s)}-${RUNNER_ARCH:-$(uname -m)}" in
    macOS-ARM64 | Darwin-arm64) name=aarch64-apple-darwin.tar.gz ;;
    macOS-X64 | Darwin-x86_64) name=x86_64-apple-darwin.tar.gz ;;
    Linux-X64 | Linux-x86_64) name=x86_64-unknown-linux-musl.tar.gz ;;
    Linux-ARM64 | Linux-aarch64) name=aarch64-unknown-linux-musl.tar.gz ;;
    Windows-*) name=x86_64-pc-windows-msvc.zip ;; # Windows on ARM runs it, too
    *) fail "There is no ready program for ${RUNNER_OS:-$(uname -s)} on ${RUNNER_ARCH:-$(uname -m)}. Build it with cargo and name it: program: PATH" ;;
  esac
  name="grepback-$version-$name"
  get "$from/$name" "$temp/$name" || fail "The program could not be fetched: $from/$name"
  # The sums that lie in this action are the better ones: who names the action by its long number has also fixed the program.
  if grep -q "  $name\$" "$here/action/sums.txt" 2> /dev/null; then cp "$here/action/sums.txt" "$temp/sums"
  else get "$from/SHA256SUMS" "$temp/sums" || fail "The list of checksums could not be fetched: $from/SHA256SUMS"; fi
  want="$(sed -n "s/^\\([0-9a-f]\\{64\\}\\)  $name\$/\\1/p" "$temp/sums" | head -1)"; is="$(sum "$temp/$name")"
  [ -n "$want" ] || fail "The list of checksums does not name $name, so it is not run."
  [ "$want" = "$is" ] || fail "The checksum of $name is wrong, so it is not run. Wanted $want, got $is"
  case "$name" in
    *.zip) unzip -q "$temp/$name" -d "$temp/out" ;;
    *) mkdir "$temp/out" && tar -xzf "$temp/$name" -C "$temp/out" ;;
  esac || fail "$name could not be unpacked."
  program="$(find "$temp/out" -type f \( -name grepback -o -name grepback.exe \) | head -1)"
  [ -n "$program" ] || fail "There is no program in $name."
fi

# ---- the check
ask() { # BASE [MORE OPTIONS]
  local b="$1"; shift
  if [ -n "$b" ]; then set -- --base "$b" "$@"; else set -- --at-most "$at_most" "$@"; fi
  "$program" -C "$folder" $how "$@" --no-color -- "${list[@]}"
}
is_there() { ask_git rev-parse -q --verify "$1^{commit}" > /dev/null; }
# actions/checkout knows other branches only as origin/NAME. It has no branch of its own with that name.
if [ -n "$base" ] && ! is_there "$base" && is_there "origin/$base"; then base="origin/$base"; fi
ask "$base" > "$temp/say" 2> "$temp/error"; code=$?

if [ $code -gt 1 ]; then
  say="$(cat "$temp/error")"; [ -n "$say" ] || say="The program ended with $code."
  # The usual reason: actions/checkout brings only the newest change, unless it is told to bring all of them.
  if [ -n "$where" ] && [ -s "$where/shallow" ]; then
    say="This copy of the project holds only its newest changes, so the older ones cannot be looked at."
    depth=; checkout=
    if [ -n "$flow" ] && [ -f "$file" ]; then
      depth="$(grep -nE '^[^#]*fetch-depth:' "$file" | grep -vE 'fetch-depth: *["'\'']?0' | cut -d: -f1 | head -1)"
      checkout="$(grep -nE '^[^#]*uses: *["'\'']?actions/checkout@' "$file" | cut -d: -f1 | head -1)"
    fi
    if [ -n "$depth" ]; then
      say="$say Change line $depth of $flow to: fetch-depth: 0"; beside error "$say" "$flow" "$depth"
    elif [ -n "$checkout" ]; then
      say="$say In $flow, line $checkout, give the step with actions/checkout these two lines:"$'\n'"  with:"$'\n'"    fetch-depth: 0"
      beside error "$say" "$flow" "$checkout"
    else
      say="$say Give the step with actions/checkout these two lines:"$'\n'"  with:"$'\n'"    fetch-depth: 0"; beside error "$say"
    fi
    printf '### Grepback could not answer\n\n<pre>%s</pre>\n' "$(printf '%s' "$say" | html)" | summary
    exit 2
  fi
  fail "$say"
fi

# The answer holds lines of the project. One of them could look like a command for GitHub, so commands are off while it is shown.
stop="stop-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
printf '::stop-commands::%s\n' "$stop"; cat "$temp/say"; printf '\n::%s::\n' "$stop"
if [ $code = 0 ]; then ok=true; title="Grepback: not more than allowed"; else ok=false; title="Grepback: more than allowed"; fi
{ printf '### %s\n\n<pre>\n' "$title"; html < "$temp/say"; printf '</pre>\n'; } | summary
[ -z "${GITHUB_OUTPUT:-}" ] || echo "ok=$ok" >> "$GITHUB_OUTPUT"
if [ $code = 1 ]; then
  grep '^MORE  ' "$temp/say" | sed 's/^MORE  //' | while IFS= read -r line; do beside error "$line"; done
  if [ -n "$flow" ] && [ -f "$file" ]; then
    for w in "${list[@]}"; do
      grep -qF -- "$w" "$file" && beside notice "$w also stands in $flow, because this check names it there. That is counted, too."
    done
  fi
  # The places in the files, beside the lines of a pull request. The program knows them only when it compares with a base.
  if [ -n "$base" ] && command -v jq > /dev/null; then
    ask "$base" --json 2> /dev/null | jq -r '.words[] | select(.ok|not) | .word as $w | .files[] | .path as $p | .places[][] | select(.hit) | [$p, .line, $w] | @tsv' |
      tr -d '\r' | sort -u | head -9 | while IFS=$'\t' read -r file line word; do
        [ "$folder" = . ] || file="$folder/$file"
        beside error "One more of it here: $word" "$file" "$line"
      done
  fi
fi
exit $code
