#!/bin/bash
# The build machines: are the files for them right? Started by ./check.sh machine
. "$(dirname "$0")/env.sh"
scripts() { for f in $(git ls-files -co --exclude-standard '*.sh' '*.command'); do bash -n "$f" || return 1; done; }
workflows() { for f in .github/workflows/*.yml; do ruby -ryaml -e 'YAML.load_file(ARGV[0]).fetch("jobs")' "$f" || return 1; done; ruby -ryaml -e 'YAML.load_file(ARGV[0]).fetch("runs")' action.yml; }
# Every action by its long number, so that nobody can change it behind our back.
pinned() { ! grep -rnE '^ *(- )?uses:' .github action.yml | grep -vE '@[0-9a-f]{40}( |$)|uses: \./'; }
step "every script can be read" scripts
step "every workflow can be read" workflows
step "foreign actions by their number" pinned
