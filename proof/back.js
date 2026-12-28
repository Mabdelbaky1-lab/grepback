// node proof/back.js PAGE.html : how often would `--back` speak? (PLAN.md, chapter 10) A word counts when it stands in files
// written by hand, was there at least MIN times before it went, and stayed away for at least DAYS.
const { readFileSync } = require("node:fs");
const openPage = new Function(readFileSync(__dirname + "/../web/reader.js", "utf8") + "return openPage")();
(async () => {
  const data = /<script type="text\/plain" id="data">([^<]*)</.exec(readFileSync(process.argv[2], "utf8"))[1];
  const p = await openPage(new Uint8Array(Buffer.from(data, "base64")));
  const n = p.changes.length, day = (i) => p.changes[i][1] / 86400;
  for (const [min, days] of [[1, 0], [1, 90], [3, 90], [5, 90], [5, 365]]) {
    const by = new Map();
    p.names.forEach((w, i) => {
      if (!p.files[i] || w.length < 4) return;
      let top = 0, gone = -1;
      for (const [s, c] of p.hits(i)) {
        if (gone >= 0) { if (top >= min && day(s) - day(gone) >= days) by.set(s, [...(by.get(s) || []), w]); gone = -1; top = 0; }
        top = Math.max(top, c);
        if (!c) gone = s;
      }
    });
    const late = [...by.keys()].filter((s) => s >= n - 200);
    console.log(`${p.head.name}: at least ${min} times, away ${days} days: ${by.size} of ${n} changes speak, ${late.length} of the last 200`, min > 2 ? [...by.values()].flat().slice(0, 12).join(" ") : "");
  }
})();
