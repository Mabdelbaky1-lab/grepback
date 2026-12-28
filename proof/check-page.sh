#!/bin/bash
# The page: the same numbers as the list, and a person can use it. Started by ./check.sh page. Needs Node and Google Chrome.
. "$(dirname "$0")/env.sh"; need_stdnum
command -v node > /dev/null || { echo "This check needs node on the PATH" >&2; exit 2; }
cp web/texts.js "$lab/texts.js"
step "the texts" python3 -I tools/texts.py
step "texts.js fits to texts.csv" cmp web/texts.js "$lab/texts.js"
step "program and page" bash build.sh
step "the page against the list" node proof/page.js "$gb" "$stdnum" lab/page.html
step "the sample in parts" python3 -I tools/parts.py compare samples/awake.page samples/parts
step "pages of small projects" bash proof/small_pages.sh "$gb" lab/small
rm -rf lab/looks
step "a person uses the page" node proof/person.mjs lab/page.html lab/looks lab/small
