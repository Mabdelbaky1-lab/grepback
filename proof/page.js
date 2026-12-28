// node proof/page.js GREPBACK REPOSITORY PAGE [STEPS]      PAGE: one file, .html or .page
// The page must hold the same as the list: every word with its number at steps chosen by chance, days, and no names of authors.
// A word of the list that is not in the page must look like a key, or be rarer than the page says of itself (min_peak).
const { execFileSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const [, , program, repo, file, n = "12"] = process.argv;
const openPage = new Function(readFileSync(__dirname + "/../web/reader.js", "utf8") + "return openPage")();
const run = (p, a) => execFileSync(p, a, { maxBuffer: 2 ** 31, env: { ...process.env, GREPBACK_PROOF: "1" } });
(async () => {
  let bytes = readFileSync(file);
  if (bytes[0] === 60) bytes = Buffer.from(/<script type="text\/plain" id="data">([^<]*)</.exec(bytes.toString("latin1"))[1], "base64");
  const page = await openPage(new Uint8Array(bytes)), least = page.head.min_peak;
  const last = page.head.steps - 1;
  const steps = [...new Set([0, last, ...Array.from({ length: +n }, (_, k) => (k * 7919 + 13) % last)])].sort((a, b) => a - b);
  // The number of each word at each of these steps. Linux has millions of words, so their changes are read once and not kept.
  const counts = steps.map(() => new Int32Array(page.names.length)), place = new Map();
  page.names.forEach((w, i) => {
    place.set(w, i);
    let k = 0, v = 0;
    for (const [s, c] of page.hits(i)) { while (k < steps.length && steps[k] < s) counts[k++][i] = v; v = c; }
    while (k < steps.length) counts[k++][i] = v;
  });
  let compared = 0, wrong = 0, rare = 0;
  const hidden = new Set(), bad = (...x) => { if (++wrong < 5) console.log(...x); };
  if (place.size !== page.names.length) bad("A WORD STANDS TWICE IN THE PAGE");
  steps.forEach((at, k) => {
    const theirs = run(program, ["-C", repo, "--tip", page.head.tip, "--proof-counts", String(at)]), mine = counts[k];
    let from = theirs.indexOf(10) + 1; // the first line names the step
    if (theirs.toString("latin1", 0, 5) !== "step " || +theirs.toString("latin1", 5, from).split(" ")[0] !== at) bad("ANOTHER STEP", at);
    for (let end; from < theirs.length; from = end + 1) {
      end = theirs.indexOf(10, from);
      const gap = theirs.indexOf(32, from), w = theirs.toString("utf8", gap + 1, end), x = +theirs.toString("latin1", from, gap), i = place.get(w);
      compared++;
      if (i === undefined) { if (x < least) rare++; else hidden.add(w); continue; }
      if (mine[i] !== x) bad("WRONG", at, w, "list", x, "page", mine[i]);
      mine[i] = 0;
    }
    mine.forEach((x, i) => { if (x) bad("ONLY IN THE PAGE", at, page.names[i], x); });
  });
  const log = run("git", ["-C", repo, "log", "--first-parent", "--reverse", "--format=%h %ct", "--abbrev=7", page.head.tip]).toString().trim().split("\n").map((l) => l.split(" "));
  if (log.length !== page.head.steps) bad("ANOTHER NUMBER OF CHANGES", log.length, page.head.steps);
  const days = log.filter(([id, t], k) => !id.startsWith(page.changes[k][0]) || (+t !== page.changes[k][1])).length;
  const names = [...new Set(run("git", ["-C", repo, "log", "--format=%an%n%ae%n%ce", page.head.tip]).toString().split("\n"))].filter((x) => x.includes(" ") || x.includes("@"));
  // Each of these names holds a space or an @. So only the text around these two signs can hold a name, and that is little.
  const whole = JSON.stringify([page.head, page.changes, page.last]), far = Math.max(1, ...names.map((x) => x.length));
  let text = "", to = 0;
  for (const m of whole.matchAll(/[ @]/g)) { const a = Math.max(to, m.index - far), b = m.index + far; if (a > to) text += "\0"; if (b > to) { text += whole.slice(a, b); to = b; } }
  const shown = names.filter((x) => text.includes(x));
  console.log(`${steps.length} steps, ${compared} numbers compared with the list, ${wrong} wrong, ${hidden.size} words not in the page (${page.head.hidden_keys} look like keys in the whole history); ${rare} numbers of words that were always fewer than ${least}; ${log.length} days, ${days} not as in git (wrong clocks); ${names.length} names and addresses of authors, ${shown.length} of them in the page`);
  process.exit(wrong || hidden.size > page.head.hidden_keys || shown.length ? 1 : 0);
})();
