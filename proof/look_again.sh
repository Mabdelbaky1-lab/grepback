#!/bin/bash
# proof/look_again.sh RUN OUT : takes the pages that an earlier run of the workflow "pages" has made and proved, puts them together as a site,
# looks at it like a visitor and writes down everything that can be read. So a change of the look needs no new page of Linux (20 minutes).
# Needs gh and GH_TOKEN. It always ends with 0; the last line says how it went.
here=$(cd "$(dirname "$0")/.." && pwd); cd "$here" || exit 0; bad=; unset PROJECTS # the workflow has its own meaning for it
rm -rf lab/again lab/again-site; mkdir -p lab/again "$2"
gh run download "$1" -R "${GITHUB_REPOSITORY:-Mabdelbaky1-lab/grepback}" -p 'page-*' -D lab/again-artifacts || bad="the pages of the run $1 were not found"
for d in lab/again-artifacts/page-*; do mv "$d"/* lab/again/; done
[ -n "$bad" ] || ONLY="$(ls lab/again | tr '\n' ' ')" LAST=none node site/make.mjs site lab/again lab/again-site || bad="no site"
[ -n "$bad" ] || node site/look.mjs lab/again-site "$2/looks" || bad="the look"
[ "$bad" = "no site" ] || node site/read.mjs lab/again-site "$2/looks/texts" || bad="$bad the reading"
if [ -z "$bad" ]; then echo "PROJECT look-$1 ok"; else echo "PROJECT look-$1 bad: $bad"; fi
