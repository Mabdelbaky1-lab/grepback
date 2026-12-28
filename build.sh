#!/bin/bash
# ./build.sh [REPOSITORY [WORD]] : builds the program, target/release/grepback, and a page to look at, lab/page.html.
# Without a name the page shows python-stdnum when it lies in lab/, else this project. Needs Rust, Python and nothing else.
set -e
. "$(dirname "$0")/proof/env.sh"
python3 -I tools/texts.py
cargo build --release --offline --locked
if [ -n "$1" ]; then "$gb" -C "$1" --page lab/page.html ${2:+"$2"}
elif [ -d "$stdnum" ]; then "$gb" -C "$stdnum" --tip "$known" --page lab/page.html Boston --title python-stdnum --url https://github.com/arthurdejong/python-stdnum --tales samples/python-stdnum.tsv
else "$gb" --page lab/page.html; fi
