# The ready pages

`make.mjs` makes them, `.github/workflows/pages.yml` runs it. It works the same on any computer with Node, Python, git and Google Chrome:

```
./build.sh
bash proof/site.sh                 # small projects, everything from the first step to a week in which something fails
node site/serve.mjs lab/site       # then open the address that it names
```

**A new project:** one entry in `projects.json` (its first lines explain each field) and its sentences in `samples/NAME.tsv`. Look first which paths list people, translations or copies of other projects, and put them into `not`. A sentence says nothing that the numbers could prove wrong: write `{n}`, `{u}` or `{most}` ("At most 12 times", or "Now 12 times, the most so far") and no number.

Write the sentences after looking, never from memory. The workflow "measure" does that on GitHub's computers: `projects: page-NAME`, `words` prints the numbers of these words (`facts.mjs`), `where` the folders and changes behind them (`proof/where.py`), and the artifact also has every folder and every list of people, for `not`.

**Before a page is published,** its owner looks at it:

1. Start the workflow "pages" by hand, without "publish". It lays down `site-to-look-at`, and `pictures-of-the-site` with pictures and with everything that can be read on the pages as text files (`read.mjs`).
2. Read the texts, or unpack the site and run `node site/serve.mjs FOLDER`. Look for names of people, at the first words, at the sentences, at both languages.
3. Write the day into `looked_at` of the project. Only such projects are ever published, by hand or on Mondays.

A page is published only when its proof is right: its numbers are those of the list, the words with a story are counted once more by git alone, its parts are the same as the one file, and no message, no line of code and no full name or address of an author is in it. When that fails, the page of last week stays, and the run is red.

**A very large project** (Linux: 78,000 changes, seven million words): nothing is left out for its size. The first view loads the changes, the head and the blocks of the first words; each other word one or two files of at most 128 KB. A page above 300 MB is refused: then `"least": 3` leaves out words that never stood there three times at once, and the page says so to whoever types one. `"every": "month"` makes it anew only when the page on the web is four weeks old; when that fails, the next Monday tries again.

The address is `https://ACCOUNT.github.io/grepback/`. For the first time: Settings, Pages, Source "GitHub Actions".
