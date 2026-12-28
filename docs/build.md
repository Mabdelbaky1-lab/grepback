# Keep an old name from growing again

You move from `getUser` to `fetchUser`. That takes months, and in the meantime somebody writes `getUser` again. This check ends with an error when that happens.

```
grepback getUser --at-most 8
```

It ends with 0 when there are at most 8, with 1 when there are more, and with 2 when it could not answer. To find today's number: `grepback getUser --to fetchUser` shows the command at its end. `--at-most 0` keeps a word out for good.

Or without a number: not more than on the main branch. Then it also shows the lines that are too many.

```
grepback getUser --base origin/main
```

## GitHub

```yaml
on: [push, pull_request]
jobs:
  old-names:
    runs-on: ubuntu-latest
    permissions: { contents: read }
    steps:
      - uses: actions/checkout@v7
      - uses: Mabdelbaky1-lab/grepback@v1
        with:
          words: |
            getUser
            oldClient
          at-most: 8
```

The number holds for each word. To compare with the branch into which a pull request goes, the check needs the whole history. `actions/checkout` brings only the newest change, unless you write `fetch-depth: 0`:

```yaml
on: pull_request
jobs:
  old-names:
    runs-on: ubuntu-latest
    permissions: { contents: read }
    steps:
      - uses: actions/checkout@v7
        with: { fetch-depth: 0 }
      - uses: Mabdelbaky1-lab/grepback@v1
        with:
          words: getUser
          base: ${{ github.base_ref }}
```

When that line is missing, the check says which line of your file has to be changed. It takes the ready program of its own version, compares its SHA-256 and runs it. It uses no other action. The answer stands beside the build and in its summary.

## GitLab

```yaml
old-names:
  image: alpine:latest
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
  variables: { GIT_DEPTH: "0" }
  script:
    - file=grepback-1.0.0-x86_64-unknown-linux-musl.tar.gz
    - from=https://github.com/Mabdelbaky1-lab/grepback/releases/download/v1.0.0
    - wget -q "$from/$file" "$from/SHA256SUMS"
    - grep "  $file\$" SHA256SUMS | sha256sum -c -
    - tar -xzf "$file"
    - ./grepback getUser --base "$CI_MERGE_REQUEST_DIFF_BASE_SHA" --not .gitlab-ci.yml
```

Any other build machine works in the same way: the whole history, the program, one line.

## Before you push

The check reads commits, not open files. So it fits before a push, not before a commit. Put this into `.git/hooks/pre-push` and make the file executable (`chmod +x .git/hooks/pre-push`):

```
#!/bin/sh
grepback getUser --base "$(git merge-base HEAD origin/main)"
```

`git merge-base HEAD origin/main` names the commit at which your branch left the main branch. So only what your branch added counts. With `--base origin/main` alone a branch that is some days old can fail although it added nothing, because others have removed some in the meantime. The answer then says so.

## Good to know

- **The check judges each state by itself.** The picture leaves a file out for its whole stay when it was once too large or had a very long line. The check does not: it asks only what the files are like now. So its number can be higher than that of the picture. The command that `--to` shows already holds the number of the check.
- **The name in your build file.** The action leaves out the file that runs it, and says so below the answer. On another build machine that file is counted like every other one: leave it out with `--not .gitlab-ci.yml`.
- Files that are not counted (lock files, copies of other projects) are named below the answer, with number and path, when the word stands there.
- `-i` ignores upper and lower case, `-p` also finds parts of names (`User` in `getUser`), `-s` finds all words with this start. In the action: `compare: any-case`, `part` or `start`.
- `--json` gives the same as fields, for your own script.
