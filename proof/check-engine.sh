#!/bin/bash
# The engine: does it count right? Started by ./check.sh engine
. "$(dirname "$0")/env.sh"; need_stdnum
step "form of the code" cargo fmt --check
step "clippy" cargo clippy --offline --locked --all-targets -- -D warnings
step "tests of the engine" cargo test --offline --locked -p grepback-git -p grepback-core
step "build" cargo build --offline --locked --release
step "python-stdnum against git" python3 -I proof/against_git.py "$gb" "$stdnum" --steps 60 --words 60
[ -d lab/small.git ] || step "an invented history" python3 -I proof/invent.py lab/small.git 2000
step "the invented history against git" python3 -I proof/against_git.py "$gb" lab/small.git --steps 20 --words 20
