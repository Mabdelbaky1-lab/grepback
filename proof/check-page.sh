#!/bin/bash
# The page: the same numbers as the list, and a person can use it. Started by ./check.sh page. Needs Node and Google Chrome.
# bash proof/check-page.sh safari : the same looks with the engine of the real Safari, on a Mac with Swift.
. "$(dirname "$0")/env.sh"; need_stdnum
command -v node > /dev/null || { echo "This check needs node on the PATH" >&2; exit 2; }
kind="${1:-chrome}"
if [ "$kind" = chrome ]; then
  cp web/texts.js "$lab/texts.js"
  step "the texts" python3 -I tools/texts.py
  step "texts.js fits to texts.csv" cmp web/texts.js "$lab/texts.js"
  step "program and page" bash build.sh
  step "the page against the list" node proof/page.js "$gb" "$stdnum" lab/page.html
  step "the sample in parts" python3 -I tools/parts.py compare samples/awake.page samples/parts
  step "the page's own reader of parts" node proof/parts.mjs samples/awake.page samples/parts
  step "pages of small projects" bash proof/small_pages.sh "$gb" lab/small
  step "pages for the web" bash proof/web_pages.sh "$gb" "$stdnum" lab/page.html
fi
rm -rf "$lab/looks-$kind"
step "a person uses the page" node proof/person.mjs lab/page.html "lab/looks-$kind" lab/small "$kind"
step "a person uses the page for the web" node proof/web.mjs lab/web lab/page.html "lab/looks-$kind" "$kind" lab/open
