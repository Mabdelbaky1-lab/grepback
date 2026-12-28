#!/bin/bash
# The program for the terminal: does it answer right, and does it keep its promises? Started by ./check.sh program
. "$(dirname "$0")/env.sh"; need_stdnum
step "tests of the program" cargo test --offline --locked -p grepback
step "build" cargo build --offline --locked --release
step "the table of answers" python3 -I proof/table.py "$gb" "$stdnum"
step "every command of the documents, as it stands there" python3 -I proof/readme.py "$gb" "$stdnum"
step "the tour, with real keys" python3 -I proof/try.py "$stdnum"
