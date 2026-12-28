# How it works

**Git has already compared all your files. Grepback reads the result.**

## What git keeps

Git keeps every version of every file. To save room it does not store each one whole. In a *pack*, the file in which git keeps most of a history, most versions are stored as a recipe: "take that other version, copy these parts of it, put these new letters between them."

Say these two lines are a version that is stored whole:

```
user = getUser(id)
show(user)
```

An older version had another name in it. Its recipe is short:

| Step | Text |
|---|---|
| copy 7 letters from the start | `user = ` |
| insert 9 letters | `fetchUser` |
| copy the rest, from letter 14 on | `(id)`, new line, `show(user)` |

## What Grepback does with it

To count the words of the older version, it does not read the whole text again. It starts with the counts of the other version. What nobody copied goes away: one `getUser`. What was inserted comes in: one `fetchUser`. Everything else is the same, because it was copied.

```
words of a version  =  words of the version it was made from  -  words that were not copied  +  words that were inserted
```

One thing needs care: the end of a copied part can lie inside a word. Git could just as well copy `User` and insert only `fetch`. So a word at such an edge is looked at on both sides and never taken from the recipe alone.

This is done **for all words at once**, once for each stored recipe. How often is a word in the project after a change? That is the sum over all files that were there. When a file goes from one version to the next, only the short differences between the two are added. The result is a list: for each word, the changes at which its number became another one. It lies in `.git/grepback`. After that a question is not a search any more, only a look into the list. A new commit adds a small piece to it.

## How much is that worth?

The recipes alone make the counting 1.4 to 3.3 times as fast as reading each different version once. The larger part of the speed has two other reasons: all words are counted together instead of one word again and again, and all processors help. For a single question git alone is often as quick.

| Apple M5, 10 processors, 28 December 2026 | python-stdnum, 871 changes | git itself, 24,652 changes |
|---|---|---|
| Grepback: all words, and the first question | 58 ms | 1,334 ms |
| the same with one thread | 149 ms | 5,480 ms |
| Grepback: every later question | 9 ms | 19 ms |
| `git log -S`, one word | 108 ms | 4,598 ms |
| `git log -S`, one word, shared by ten processes | 64 ms | 1,100 ms |

The middle of five runs, other programs were open. git got the same line of history and the same word (`Boston`, `sha1_to_hex`). Measure it yourself: `proof/times.py`.

It still has to unpack the texts: a recipe says what was copied, not what was left out. What it saves is cutting them into words and counting.

## How do I know that the numbers are right?

A second program, written separately in Python, takes the files as git gives them, counts every word in them, and compares: millions of numbers, none different. You can run it yourself: `proof/against_git.py`. The tests also damage files on purpose, thousands of times. The answer must then be right or an error, never a wrong number.

The answer is exact, with these rules:

- **A word** is an unbroken run of letters, digits and `_` in any script. Upper and lower case are different, unless you ask with `-i`.
- **The history** is the main line. A branch counts from the day on which it was merged.
- **Left out** are lock files, folders with copies of other projects, minified files, binary files, and files over 2 MB. `--left-out` names them, `--with all` counts them.
- **"Gone" and "never"** are said only after a look into the files that are not counted; "never" also only after a search on all branches of your copy, merged or not. When not everything could be searched, it says so.

## Who thought of it first?

Not me. In 2012 Anat Bremler-Barr, Shimrit Tzur David, David Hay and Yaron Koral searched web traffic in this way: pages that were sent as "copy this from a dictionary, insert that", without unpacking them first ([Decompression-Free Inspection: DPI for Shared Dictionary Compression over HTTP](https://doi.org/10.1109/INFCOM.2012.6195576), INFOCOM 2012). Here the same thought counts all words of a git history. I know of no other tool that does this for git; if you know one, tell me.
