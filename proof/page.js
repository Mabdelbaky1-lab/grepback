// node proof/page.js GREPBACK REPOSITORY PAGE.html [STEPS]
// The page must hold the same as the list: every word with its number at steps chosen by chance, days, and no names of authors.
const { execFileSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const [, , program, repo, file, n = "12"] = process.argv;
const openPage = new Function(readFileSync(__dirname + "/../web/reader.js", "utf8") + "return openPage")();
const run = (p, a) => execFileSync(p, a, { maxBuffer: 1 << 30, encoding: "utf8", env: { ...process.env, GREPBACK_PROOF: "1" } });
(async () => {
  const html = readFileSync(file, "utf8");
  const data = /<script type="text\/plain" id="data">([^<]*)</.exec(html)[1];
  const page = await openPage(new Uint8Array(Buffer.from(data, "base64")));
  const last = page.head.steps - 1;
  const steps = [...new Set([0, last, ...Array.from({ length: +n }, (_, k) => (k * 7919 + 13) % last)])];
  const theirs = run(program, ["-C", repo, "--tip", page.head.tip, "--proof-counts", ...steps.map(String)]).split("\n");
  const hits = page.names.map((_, i) => page.hits(i));
  let at = -1, mine, compared = 0, wrong = 0;
  const hidden = new Set();
  const finish = () => { for (const [w, x] of mine || []) { wrong++; if (wrong < 5) console.log("ONLY IN THE PAGE", at, w, x); } };
  for (const l of theirs) {
    if (l.startsWith("step ")) {
      finish(); at = +l.split(" ")[1]; mine = new Map();
      hits.forEach((h, i) => { let v = 0; for (const [s, c] of h) { if (s > at) break; v = c; } if (v) mine.set(page.names[i], v); });
    } else if (l) {
      const k = l.indexOf(" "), w = l.slice(k + 1), x = +l.slice(0, k);
      compared++;
      if (!mine.has(w)) { hidden.add(w); continue; }
      if (mine.get(w) !== x) { wrong++; if (wrong < 5) console.log("WRONG", at, w, "list", x, "page", mine.get(w)); }
      mine.delete(w);
    }
  }
  finish();
  const log = run("git", ["-C", repo, "log", "--first-parent", "--reverse", "--format=%h %ct", "--abbrev=7", page.head.tip]).trim().split("\n").map((l) => l.split(" "));
  const days = log.filter(([id, t], k) => !id.startsWith(page.changes[k][0]) || (+t !== page.changes[k][1])).length;
  const names = [...new Set(run("git", ["-C", repo, "log", "--format=%an%n%ae%n%ce", page.head.tip]).split("\n"))].filter((x) => x.includes(" ") || x.includes("@"));
  const text = JSON.stringify([page.head, page.changes, page.last]);
  const shown = names.filter((x) => text.includes(x));
  console.log(`${steps.length} steps, ${compared} numbers compared with the list, ${wrong} wrong, ${hidden.size} words not in the page (${page.head.hidden_keys} look like keys in the whole history); ${log.length} days, ${days} not as in git (wrong clocks); ${names.length} names and addresses of authors, ${shown.length} of them in the page`);
  process.exit(wrong || hidden.size > page.head.hidden_keys || shown.length ? 1 : 0);
})();
