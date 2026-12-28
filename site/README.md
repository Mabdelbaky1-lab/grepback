# The ready pages

`make.mjs` makes them, `.github/workflows/pages.yml` runs it. It works the same on any computer with Node, Python, git and Google Chrome:

```
./build.sh
bash proof/site.sh                 # small projects, everything from the first step to a week in which something fails
node site/serve.mjs lab/site       # then open the address that it names
```

**A new project:** one entry in `projects.json` (its first lines explain each field) and its sentences in `samples/NAME.tsv`. Look first which paths list people, translations or copies of other projects, and put them into `not`. A sentence says nothing that the numbers could prove wrong: write `{n}` or `{u}` and no number.

**Before a page is published,** its owner looks at it:

1. Start the workflow "pages" by hand, without "publish". It lays down `site-to-look-at`.
2. Unpack it and run `node site/serve.mjs FOLDER`. Look for names of people, at the first words, at the sentences, at both languages.
3. Write the day into `looked_at` of the project. Only such projects are ever published, by hand or on Mondays.

A page is published only when its proof is right: its numbers are those of the list, its parts are the same as the one file, and no message, no line of code and no full name or address of an author is in it. When that fails, the page of last week stays, and the run is red.

The address is `https://ACCOUNT.github.io/grepback/`. For the first time: Settings, Pages, Source "GitHub Actions".
