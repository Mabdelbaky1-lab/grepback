<p align="center"><img src="docs/sign.svg" width="72" height="72" alt=""></p>
<h1 align="center">Grepback</h1>
<p align="center"><b>Type any word. See its life in your code: when it came, how often it was used, when it left, and why.</b></p>
<p align="center">English | <a href="README.ar.md">العربية</a></p>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/boston-en-dark.png"><img src="docs/boston-en.png" alt="The word Boston in the project python-stdnum, drawn as a shape in layers of years, the newest year on top. It begins thin in July 2010, grows wider every year to 526 uses, and is cut off flat on 3 May 2026."></picture>

```
grepback Boston
```

A Python library for ID numbers had a street in Boston in 524 of its 804 files: the postal address in the licence text. In May 2026 one change took all 526 out. No search in today's files can tell you that.

**What it is not:** it counts words, it does not understand code. And for one single question git alone is often as quick (`git log -S`). Grepback is for the second question, for the whole life in one look, and for a check that nobody has to remember.

| You ask | You type |
|---|---|
| Was this here before, and why did it go? | `grepback getUser --why` |
| The same in a few lines, also for a coding agent | `grepback getUser --was` |
| When will the old name be gone? | `grepback getUser --to fetchUser` |
| Stop the build when the old name grows again | `grepback getUser --at-most 8` |
| What came and what went since the last version? | `grepback --new v2.1` |
| The whole history as one page, for any browser, also offline | `grepback --page history.html` |

For a web server, `grepback --page site/` writes the page in parts, so that it loads quickly also for a large project. For a project of somebody else add `--public`: then it shows no messages and no lines of code.

## Keep the old name from growing again

On GitHub these lines are enough. When somebody adds a ninth `getUser`, the build fails:

```yaml
- uses: actions/checkout@v7
- uses: Mabdelbaky1-lab/grepback@v1
  with: { words: getUser, at-most: 8 }
```

With the main branch in place of a number it also shows the new lines. For that, for GitLab and for a check before you push: [docs/build.md](docs/build.md). For coding agents, ten lines to paste: [docs/agents.md](docs/agents.md).

## Get it

- **Ready to run**, for Mac, Windows and Linux: [the newest release](https://github.com/Mabdelbaky1-lab/grepback/releases/latest). Unpack it and put `grepback` where your other programs are. It carries no paid signature, so Mac and Windows warn when it came through a browser. The next way has no warning.
- **With Rust:** `cargo install --locked --git https://github.com/Mabdelbaky1-lab/grepback grepback`
- **From the source,** with a page to look at (`lab/page.html`): `./build.sh`. It needs Rust and Python, no other library; tried with Rust 1.101, and it should work from 1.82 on.

Then try it on the project in the picture:

```
git clone https://github.com/arthurdejong/python-stdnum
cd python-stdnum
grepback Boston
grepback Boston --why
```

<img src="docs/film-en.gif" width="720" alt="A film of 15 seconds: the word Boston is typed, its shape grows with each letter, a line marks the day on which it was cut off, and beside it stand the message of the change and the last lines.">

## What it promises

- **A number is right, or it is not shown.** A second program, written separately, compared millions of them with git: none was different. "Never" is said only after a look at all branches of your copy, merged or not, and at the files that are not counted. When not everything could be searched, it says so.
- **It only reads.** It writes its own list into `.git/grepback`, and a page where you say. Nothing leaves your computer.
- **It says what happened, not who is to blame.** The author is named only where you ask about one change (`--why`, `--came`, `--at`), in your own terminal, as git does. From pages their full names are cut out.
- **What looks like a password is hidden.** These are rules, not a guarantee.

## How fast

Git stores most versions of a file as a difference to another one. Grepback reads these differences and counts all words of the history at once: [how it works, on one page](docs/how.md).

| The history of git itself, 24,652 changes; Apple M5, 10 processors, 28 December 2026 | Time |
|---|---|
| Grepback, the first question (it counts all words) | 1.3 s |
| Grepback, every later question | 0.02 s |
| `git log -S`, each question | 4.6 s |
| `git log -S`, shared by ten processes, each question | 1.1 s |

The middle of five runs, made with `proof/times.py`.

---

`grepback --help` shows everything. `./check.sh` runs all checks. Free under the MIT licence. AI tools helped in the process.
