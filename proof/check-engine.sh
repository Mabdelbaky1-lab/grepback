#!/bin/bash
# The engine: does it count right? Started by ./check.sh engine
. "$(dirname "$0")/env.sh"; need_stdnum
step "form of the code" cargo fmt --check
step "clippy" cargo clippy --offline --locked --all-targets -- -D warnings
step "tests of the engine" cargo test --offline --locked -p grepback-git -p grepback-core
step "build" cargo build --offline --locked --release --bins --examples
step "python-stdnum against git" python3 -I proof/against_git.py "$gb" "$stdnum" --steps 40 --words 40
step "python-stdnum without two folders and a file, against git" python3 -I proof/against_git.py "$gb" "$stdnum" --steps 8 --words 10 --not tests --not stdnum/es --not NEWS
[ -d lab/small.git ] || step "an invented history" python3 -I proof/invent.py lab/small.git 2000
step "the invented history against git" python3 -I proof/against_git.py "$gb" lab/small.git --steps 20 --words 20
# Differences that no git would choose, and that are right.
odd() { rm -rf lab/odd.git; python3 -I proof/odd_packs.py lab/odd.git "$1" 150 "$2" && python3 -I proof/against_git.py "$gb" lab/odd.git --steps 150 --words 0 --regex 0; }
n=0; for kind in tree chain two; do n=$((n + 1)); step "odd differences: $kind" odd $n $kind; done
# The page in parts and the page as one file say the same.
both() { rm -rf lab/both; target/release/examples/pages "$1" lab/both "${@:2}" && python3 -I tools/parts.py compare lab/both/one.page lab/both/parts; }
step "parts and one file: python-stdnum" both "$stdnum" Boston isdigit
step "parts and one file: python-stdnum, public" both "$stdnum" --public --not tests Boston
step "parts and one file: invented" both lab/small.git
rm -rf lab/both lab/odd.git
