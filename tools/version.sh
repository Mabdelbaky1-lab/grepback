#!/bin/bash
# bash tools/version.sh [TAG] : the version stands in Cargo.toml, in CHANGELOG.md and in the tag. It prints what CHANGELOG.md says about it,
# and ends with 1 when the three do not say the same. Without a tag the changelog may still say "not released yet".
set -eu
cd "$(dirname "$0")/.."; tag="${1:-}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
grep -A1 '^name = "grepback"$' Cargo.lock | grep -qF "version = \"$version\"" || { echo "Cargo.lock is of another version than $version" >&2; exit 1; }
if [ -n "$tag" ] && [ "$tag" != "v$version" ]; then echo "The tag is $tag, but Cargo.toml says $version" >&2; exit 1; fi
head="$(grep -m1 "^## $version " CHANGELOG.md || true)"
[ -n "$head" ] || { echo "CHANGELOG.md says nothing about $version" >&2; exit 1; }
if [ -n "$tag" ] && ! printf '%s' "$head" | grep -qE '[0-9]{4}-[0-9]{2}-[0-9]{2}'; then echo "CHANGELOG.md has no day for $version" >&2; exit 1; fi
awk -v head="$head" '$0 == head { on = 1; next } on && /^## / { exit } on' CHANGELOG.md
