#!/bin/bash
# bash proof/site.sh [NAME ...] : the whole way of .github/workflows/pages.yml on one computer, with the small projects of site/trial.json:
# makes and proves each page, puts the site together, opens it from an address in Chrome, and then plays a week in which something fails.
# A project that is not in lab/sources/NAME.git is fetched. Afterwards: node site/serve.mjs lab/site   shows it, lab/looks/site has pictures.
. "$(dirname "$0")/env.sh"
export PROJECTS=site/trial.json LAST=none GREPBACK="$gb"; unset GITHUB_STEP_SUMMARY
[ $# -gt 0 ] || set -- python-stdnum nomangle zumala
mkdir -p lab/sources; [ -d lab/sources/python-stdnum.git ] || [ ! -d "$stdnum" ] || git clone -q --bare --single-branch "$stdnum" lab/sources/python-stdnum.git
for d in lab/made lab/site lab/site-seen lab/site-week lab/made-week lab/looks/site; do rm -rf "${root:?}/$d"; done
make() { node site/make.mjs "$@"; }
for name in "$@"; do step "the page of $name, with its proof" make page "$name" lab/made; done
step "the site" make site lab/made lab/site
step "a visitor looks at it" node site/look.mjs lab/site lab/looks/site
# Only what the owner has looked at is published.
seen() { make site lab/made lab/site-seen --seen && node -e 'const p=require(process.cwd()+"/site/trial.json").projects.filter(p=>p.on&&p.looked_at).map(p=>p.name),s=JSON.parse(require("fs").readFileSync("lab/site-seen/site.json")).projects.map(p=>p.name);if(!s.length||s.some(n=>!p.includes(n)))throw Error(s+" and not "+p)'; }
step "only what was looked at goes out" seen
# The next week: the first project fails. Its page of last week comes back from the address, byte for byte.
node site/serve.mjs lab/site 8437 > /dev/null & server=$!; trap 'kill $server 2> /dev/null' EXIT; sleep 1
week() { mkdir -p lab/made-week; shift; for n in "$@"; do cp -R "lab/made/$n" lab/made-week/; done; LAST=http://127.0.0.1:8437/ make site lab/made-week lab/site-week || return 1; diff -r lab/site lab/site-week && echo "the site is the same as last week"; }
step "a project that fails keeps its page of last week" week "$@"
broken() { rm -rf "${root:?}/lab/site-week"; mv "lab/site/$1/head.json" lab/head.keep; echo x | cat lab/head.keep - > "lab/site/$1/head.json"
  LAST=http://127.0.0.1:8437/ make site lab/made-week lab/site-week; local code=$?; mv lab/head.keep "lab/site/$1/head.json"; [ $code = 1 ]; }
step "a page of last week that is not whole is refused" broken "$1"
# A page that is made once a month: not when the one on the web is 26 days old, but with 27 days, and when there is none.
month() { local name=$1 f=lab/site/$1/files.json code=0; cp "$f" lab/files.keep
  node -e 'const fs=require("fs"),j=JSON.parse(fs.readFileSync("site/trial.json"));j.projects.forEach(p=>p.every="month");fs.writeFileSync("lab/month.json",JSON.stringify(j))'
  due() { PROJECTS=lab/month.json LAST=http://127.0.0.1:8437/ node site/make.mjs names --due "$name"; }
  for days in 0 26 27 60 none; do
    if [ $days = none ]; then rm "$f"; else node -e 'const fs=require("fs"),[f,d]=process.argv.slice(1),j=JSON.parse(fs.readFileSync("lab/files.keep"));j.made=new Date(Date.now()-d*864e5).toISOString().slice(0,10);fs.writeFileSync(f,JSON.stringify(j))' "$f" $days; fi
    case $days in 0 | 26) want="[]" ;; *) want="[\"$name\"]" ;; esac
    got=$(due); echo "$days days old: $got"; [ "$got" = "$want" ] || code=1
  done
  cp lab/files.keep "$f"; rm lab/files.keep lab/month.json; return $code; }
step "a page that is made once a month is due after four weeks" month "$1"
proved() { rm -rf "${root:?}/lab/site-week"; echo x >> "lab/made/$1/index.html"; make site lab/made lab/site-week; [ $? = 1 ]; }
step "a file that changed after its proof is refused" proved "$1"
kill $server; for d in lab/made lab/site-seen lab/site-week lab/made-week; do rm -rf "${root:?}/$d"; done
echo "all right"
