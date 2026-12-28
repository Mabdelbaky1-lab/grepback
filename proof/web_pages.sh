#!/bin/bash
# bash proof/web_pages.sh GREPBACK REPOSITORY PAGE.html : python-stdnum as a page for the web, lab/web, and as one with --public, lab/open.
# The parts must hold the same as PAGE.html, which is the same project as one file, for a second program and for the page's own reader.
. "$(dirname "$0")/env.sh"; set -e
gb="$1"; repo="$2"; page="$3"; rm -rf lab/web lab/open
same=(--tip "$known" Boston --title python-stdnum --url https://github.com/arthurdejong/python-stdnum --tales samples/python-stdnum.tsv)
"$gb" -C "$repo" --page lab/web/ "${same[@]}"
"$gb" -C "$repo" --page lab/open/ "${same[@]}" --public --licence LGPL-2.1
python3 -I tools/parts.py compare "$page" lab/web
node proof/parts.mjs "$page" lab/web
