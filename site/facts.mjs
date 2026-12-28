// node site/facts.mjs FOLDER WORD ... : what the numbers of a made page say about these words, one line each, for writing the sentences of
// samples/NAME.tsv. FOLDER is a page in parts (grepback --page FOLDER/). Every sentence is written after this, never from memory.
//   word | files | changes | came DAY CHANGE | most N DAY | now N, or gone DAY CHANGE (N before) | how often it left and came back | N at the end of each year
import fs from 'node:fs'; import path from 'node:path';
const [, , folder, ...words] = process.argv, web = new URL('../web/', import.meta.url), read = f => fs.readFileSync(new URL(f, web), 'utf8');
const { openParts } = new Function(read('reader.js') + read('parts.js') + 'return{openParts}')();
const B = await openParts(async n => { const f = path.join(folder, n); return fs.existsSync(f) ? { status: 200, bytes: new Uint8Array(fs.readFileSync(f)) } : { status: 404 } });
// As on the page: time runs forward only.
let t = 0; const at = B.changes.map(c => t = Math.max(t, c[1])), day = i => new Date(at[i] * 1000).toISOString().slice(0, 10), id = i => B.changes[i][4], N = at.length;
const years = []; for (let y = +day(0).slice(0, 4); y <= +day(N - 1).slice(0, 4); y++) { let k = -1; for (let a = 0, b = N; a < b;) { const m = (a + b) >> 1; if (+day(m).slice(0, 4) <= y) { k = m; a = m + 1 } else b = m } years.push([y, k]) }
console.log(`${B.head.name}: ${N} changes, ${day(0)} to ${day(N - 1)}, ${B.head.words} words, at least ${B.head.min_peak} at once, tip ${B.head.tip}`);
for (const w of words) {
  await B.need(w); const x = B.word(w); if (!x) { console.log(`${w} | not in the page`); continue }
  const h = x.hits, [last, now] = h.at(-1), top = h.reduce((a, b) => b[1] > a[1] ? b : a), backs = h.filter((s, k) => k && !h[k - 1][1]).length;
  const then = k => { let v = 0; for (const [s, c] of h) { if (s > k) break; v = c } return v };
  console.log([w, `${x.files} files`, `${h.length} changes`, `came ${day(h[0][0])} ${id(h[0][0])} with ${h[0][1]}`, `most ${top[1]} ${day(top[0])}`, now ? `now ${now}` : `GONE ${day(last)} ${id(last)} (${h.at(-2)[1]} before)`, `back ${backs}`, years.map(([y, k]) => `${String(y).slice(2)}:${then(k)}`).join(' ')].join(' | '));
}
