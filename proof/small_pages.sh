#!/bin/bash
# bash proof/small_pages.sh GREPBACK NEW_FOLDER : pages of tiny invented projects in states that large ones never have.
# Then `node proof/person.mjs PAGE.html OUT NEW_FOLDER` opens each of them, on a computer and on a phone, in both languages.
set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
gb="$1"; mkdir -p "$2"; out="$(cd "$2" && pwd)"; work="$out/work"; rm -rf "$work"; mkdir "$work"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME="Sara Example" GIT_AUTHOR_EMAIL=sara@example.org GIT_COMMITTER_NAME="Omar Sample" GIT_COMMITTER_EMAIL=omar@example.org
new() { git init -q -b main "$work/$1"; cd "$work/$1"; }
save() { git add -A; GIT_AUTHOR_DATE="$1" GIT_COMMITTER_DATE="$1" git commit -q -m "$2"; }
page() { "$gb" --page "$out/$1.html" --title "$1" ${2:+"$2"} > /dev/null; }
new one; echo "hello world" > a; save 2020-01-01T10:00:00Z "the only change"; page one hello
new second; echo "hello" > a; save 2020-01-01T10:00:00Z one; echo "hello hello" > a; save 2020-01-01T10:00:00Z two; page second hello
new long; for n in 1 2 3; do echo "hello $n" >> a; save "202$n-01-01T10:00:00Z" "change $n"; done
git clone -q --depth 1 "file://$PWD" "$work/depth1"; cd "$work/depth1"; page depth1 hello
# Asleep since years, with an old name that went steadily: no date may be shown.
new asleep; for n in $(seq 1 24); do { for k in $(seq $((60 - 2 * n))); do echo oldName; done; for k in $(seq $((2 * n))); do echo newName; done; } > a; save "$(printf '%d-%02d-01T10:00:00Z' $((2014 + (n - 1) / 12)) $(((n - 1) % 12 + 1)))" "step $n"; done; page asleep oldName
# The same until this month: here a date is right.
new awake; y=$(date +%Y); m=$((10#$(date +%m))); for n in $(seq 1 24); do { for k in $(seq $((60 - 2 * n))); do echo oldName; done; echo newName; } > a; t=$((y * 12 + m - 1 - 24 + n)); save "$(printf '%d-%02d-01T00:00:00Z' $((t / 12)) $((t % 12 + 1)))" "step $n"; done; page awake oldName
new future; echo hello > a; save 2020-01-01T10:00:00Z one; echo "hello later" > a; save 2099-01-01T10:00:00Z two; page future hello
# Left out, on a branch, a password, other signs for the same letters.
new left; mkdir vendor; echo libfoo > vendor/x.c; printf 'cafe\xcc\x81\npassword: sunshine4867\n' > a; save 2020-01-01T10:00:00Z one; rm -r vendor; save 2021-01-01T10:00:00Z two; page left
new branch; echo hello > a; save 2020-01-01T10:00:00Z one; git checkout -q -b side; echo bar > b; save 2020-01-02T10:00:00Z "add bar"; rm b; echo c > c; save 2020-01-03T10:00:00Z "bar was too slow"; git checkout -q main; GIT_COMMITTER_DATE=2020-01-04T10:00:00Z git merge -q --no-ff -m "Merge side" side; page branch hello
# Nothing left out and nothing merged, but a branch that is still open: no "never" either.
new open; echo hello > a; save 2020-01-01T10:00:00Z one; git checkout -q -b side; echo waiting > b; save 2020-01-02T10:00:00Z "add waiting"; git checkout -q main; echo "hello hello" > a; save 2020-01-03T10:00:00Z two; page open hello
# Versions made on a branch beside the main line, as many projects do, and a file that is left out and has a longer path than a phone is wide.
new beside; far=static/third/party/scripts/that/nobody/here/has/written; mkdir -p $far; echo x > $far/library.min.js; echo hello > a; save 2024-01-10T10:00:00Z one; git tag 1.0rc1; git tag 1.0; echo "hello early" > a; save 2024-06-10T10:00:00Z two
git checkout -q -b stable; for v in 2.0a1 2.0 2.0.1; do echo "fix for $v" >> b; save "2024-07-10T10:00:00Z" "fix for $v"; git tag $v; done; git checkout -q main; echo "hello early laterName" > a; save 2024-09-10T10:00:00Z three; page beside hello
# In parts for the web, too; a second program finds the same lists in both.
"$gb" --page "$out/beside.parts/" --title beside hello > /dev/null; python3 -I "$root/tools/parts.py" compare "$out/beside.html" "$out/beside.parts" > /dev/null
# Names of any kind: the longest that counts as a word, Arabic, one that left and came back nine times, two that always go together.
long="$(printf 'aVeryLongNameThatSomebodyReallyWrote%.0s' 1 2)AndItGoesOnUntilOneHundred"; new names
for n in $(seq 1 30); do { for k in $(seq $n); do echo "فاتورة = $k; pairOne pairTwo"; done; [ $((n % 3)) = 0 ] || echo "comesAndGoes comesAndGoes"; [ "$n" -lt 25 ] && echo "$long"; [ "$n" -gt 12 ] && echo "ضريبة_القيمة_المضافة"; echo end; } > a; save "$(printf '%d-%02d-03T10:00:00Z' $((2022 + (n - 1) / 6)) $(((n - 1) % 6 * 2 + 1)))" "تعديل رقم $n"; done; page names فاتورة
rm -rf "$work"; ls "$out"
