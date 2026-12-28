#!/bin/bash
# bash proof/web_pages.sh GREPBACK REPOSITORY PAGE.html : python-stdnum as a page for the web, lab/web, and as one with --public, lab/open.
. "$(dirname "$0")/env.sh"; set -e
gb="$1"; repo="$2"; page="$3"; rm -rf lab/web lab/open
# As long as this program cannot write them, the parts are cut out of the one file by a script. Then there is no public page.
if "$gb" -C "$repo" --page lab/web/ Boston --title python-stdnum --url https://github.com/arthurdejong/python-stdnum --tales samples/python-stdnum.tsv; then
  "$gb" -C "$repo" --page lab/open/ Boston --title python-stdnum --url https://github.com/arthurdejong/python-stdnum --tales samples/python-stdnum.tsv --public --licence LGPL-2.1
  python3 -I tools/parts.py compare "$page" lab/web
else
  python3 -I tools/parts.py make "$page" lab/web
  GREPBACK_WEB="$PWD/lab/web" cargo test --offline --locked -q -p grepback for_the_proof -- --ignored > /dev/null
fi
node proof/parts.mjs "$page" lab/web
