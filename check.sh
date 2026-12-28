#!/bin/bash
# ./check.sh            all checks, one after the other
# ./check.sh page       only one part: engine, page, program or machine
# Each part is a script of its own, proof/check-PART.sh. It ends with 1 when something is wrong, with 2 when something is missing.
cd "$(dirname "$0")" || exit 2
case "$1" in
  "") parts="engine program page machine" ;;
  engine | page | program | machine) parts="$1" ;;
  *) sed -n '2,4p' "$0"; exit 2 ;;
esac
for part in $parts; do
  echo "== $part"
  bash "proof/check-$part.sh"; code=$?
  [ $code = 0 ] || exit $code
done
echo "all right"
