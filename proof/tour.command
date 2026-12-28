#!/bin/bash
# A tour in the terminal, also with a double click: four questions about a real project of 15 years, python-stdnum, then your own.
# It needs ./build.sh and lab/python-stdnum.git (or the name of another copy behind it). Nothing is installed, nothing is sent.
. "$(dirname "$0")/env.sh"; [ -n "$1" ] && stdnum="$1" || need_stdnum
[ -x "$gb" ] || { echo "First build the program: ./build.sh"; exit 2; }
n=0; export LANG="${LANG:-en_US.UTF-8}"
# Inside the project, as you would do it. So the commands that it proposes are short.
ask() { (cd "$stdnum" && "$gb" "$@"); }
next() { printf '\n  \033[2m%s\033[0m ' "$1"; read -r _ || exit 0; }
show() {
  n=$((n + 1)); clear
  printf '\n  \033[1m%s of 4: %s\033[0m\n\n  $ grepback %s\n' "$n" "$1" "$2"
  shift 2; ask "$@"
}
show "a street in Boston lived for 15 years in a library for ID numbers" "Boston" Boston
next "Return: the next one"
show "was this here before, and why did it go?" "nosetests --why" nosetests --why
next "Return: the next one"
show "the old name against the new one. When is the old one gone?" "isdigit --to isdigits" isdigit --to isdigits
next "Return: the next one"
show "what came and what went since version 2.2" "--new 2.2" --new 2.2
next "Return: now you"
clear
printf '\n  Type any word, for example http, TODO or donwload. Add --why to a word that is gone.\n  An empty line ends it.\n'
while printf '\n  $ grepback '; do
  read -r line || break
  [ -n "$line" ] || break
  # Only cut at spaces: nothing that is typed here is run as a command.
  case "$line" in
    \"*\" | \'*\') words=("${line:1:${#line}-2}") ;;
    *) IFS=' ' read -r -a words <<< "$line" ;;
  esac
  ask "${words[@]}"
done
printf '\n  In a project of your own:\n\n    cd MY-PROJECT\n    "%s" someWord\n\n' "$gb"
