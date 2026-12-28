#!/bin/bash
# bash tools/take-sums.sh : after a release was published, this writes its checksums into action/sums.txt. Commit that, and let the tag v1
# stand on this commit. From then on, who names the action by its long number has also fixed the program that it takes.
set -eu
cd "$(dirname "$0")/.."
told() { sed -n "s/^$1 = \"\\(.*\\)\"/\\1/p" Cargo.toml | head -1; }
version="$(told version)"; from="${GREPBACK_FROM:-$(told repository)/releases/download/v$version}"
list="$(curl --fail --silent --show-error --location "$from/SHA256SUMS")"
[ "$(printf '%s\n' "$list" | grep -cE "^[0-9a-f]{64}  grepback-$version-")" = 5 ] || { echo "The list does not name five programs of version $version" >&2; exit 1; }
printf '%s\n' "$list" > action/sums.txt; cat action/sums.txt
major="${version%%.*}"; echo; echo "Now: git add action/sums.txt; git commit -m \"Fix the programs of $version in the action\"; git tag -f v$major; push main and v$major"
