#!/bin/bash
# bash tools/switch-on.sh [--show] : once the project is public, this takes the words "#off" out of the workflow files, so that they also start
# by themselves: check on every push, pages every Monday, release on a tag. --show only shows the lines.
set -eu
cd "$(dirname "$0")/../.github/workflows"
if [ "${1:-}" = --show ]; then grep -n '#off ' *.yml; exit; fi
for f in *.yml; do
  new="$(sed -e '/SWITCHED OFF until/d' -e 's/^\( *\)#off /\1/' "$f")"; printf '%s\n' "$new" > "$f"
done
git diff --stat .
