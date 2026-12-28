#!/bin/bash
# What action.yml does. It reads GREPBACK_WORDS, _AT_MOST, _BASE, _COMPARE, _FOLDER, _PROGRAM and _ACTION, writes `ok` into
# $GITHUB_OUTPUT and the answer into $GITHUB_STEP_SUMMARY and beside the build. It ends as the program does: 0 yes,
# 1 there is more than allowed, 2 an error.
echo "::error::The check as an action is not built yet"
exit 2
