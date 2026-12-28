<p align="center"><img src="docs/sign.svg" width="72" height="72" alt=""></p>
<h1 align="center">Grepback</h1>
<p align="center"><b>Type any word. See its life in your code: when it came, how often it was used, when it left, and why.</b></p>
<p align="center">English | <a href="README.ar.md">العربية</a></p>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/boston-en-dark.png"><img src="docs/boston-en.png" alt="The word Boston in the project python-stdnum, drawn as a shape in layers of years, the newest year on top. It begins thin in July 2010, grows wider every year to 526 uses, and is cut off flat on 3 May 2026."></picture>

A Python library for ID numbers had a street in Boston in 524 of its 804 files: the postal address in the licence text. In May 2026 one change took all 526 out. No search in today's files can tell you that.

In a project of your own:

```
grepback Boston
```

| You ask | You type |
|---|---|
| Was this here before, and why did it go? | `grepback getUser --why` |
| Stop the build when the old name grows again | `grepback getUser --at-most 8` |
| When is the old name gone? | `grepback getUser --to fetchUser` |
| What is new since the last version? | `grepback --new v2.1` |

The whole history as one page that opens in any browser, also without the internet: `grepback --page history.html`. It speaks English and Arabic.

It works for every project with a git history. It only reads, and nothing leaves your computer. When a word is "gone" or "never" there, it has also looked at merged branches and at the files that it does not count.

In an invented history of 40,000 changes on an Apple M5, the first question takes 0.3 seconds, because all words are counted at once. Every later one takes 7 milliseconds. `git log -S` needs 1.9 seconds for each word, or 0.4 with ten processes. For one single question git alone is often enough.

**Not finished yet:** there is no ready program to load down. Build it yourself: `./build.sh` makes `target/release/grepback` and a page to look at, `lab/page.html` (tested on a Mac with Rust 1.101, no other library). `./check.sh` runs all checks. Free under the MIT licence. AI tools helped in the process.
