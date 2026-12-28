// node proof/parts.mjs PAGE FOLDER : the page's own reader must find the same in the parts (FOLDER, with head.json) as in
// the one file (PAGE, .page or .html): each word, change, last line. Then parts go missing or are damaged: it must say so.
import fs from 'node:fs'; import path from 'node:path';
const [, , page, folder] = process.argv, web = new URL('../web/', import.meta.url), read = f => fs.readFileSync(new URL(f, web), 'utf8');
const { openPage, openParts, byKey } = new Function(read('reader.js') + read('parts.js') + 'return{openPage,openParts,byKey}')();
let bytes = fs.readFileSync(page); if (bytes[0] === 60) bytes = Buffer.from(/<script type="text\/plain" id="data">([^<]*)</.exec(bytes.toString())[1], 'base64');
const one = await openPage(new Uint8Array(bytes)); let bad = 0, looks = 0, asked = [];
const ok = (what, yes, seen) => { looks++; if (!yes) { bad++; console.log('WRONG', what, JSON.stringify(seen ?? null).slice(0, 300)) } };
const disk = change => async name => { asked.push(name); const f = path.join(folder, name); if (!fs.existsSync(f)) return { status: 404 }; const r = { status: 200, bytes: new Uint8Array(fs.readFileSync(f)) }; return change ? change(name, r) : r };
const error = async p => { try { await p; return 'none' } catch (e) { return e.message } };

const B = await openParts(disk());
ok('nothing but the head and the steps is loaded first', asked.every(n => n === 'head.json' || n[0] === 's'), asked);
ok('the changes', JSON.stringify(B.changes) === JSON.stringify(one.changes));
ok('an unknown part is not "never"', B.word(one.names[0]) === undefined && !B.ready(one.names[0]));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b), own = (o, w) => Object.hasOwn(o, w) ? o[w] : null; let words = 0;
for (const [i, w] of one.names.entries()) {
  await B.need(w); const x = B.word(w), s = one.hits(i); words++;
  if (!x || x.files !== one.files[i] || !same(x.hits, s)) ok(w, false, [x, s]);
  if (!s[s.length - 1][1]) { const a = B.about(w); if (!a || !same(a.last, own(one.last, w)) || !same(a.still, own(one.still, w))) ok('last lines of ' + w, false, a) }
}
looks += words;
for (const w of ['zebra', 'a', '0', '', 'ΟΔΟΣ', 'zzzz', '\u{1f600}', '\uffff', 'q'.repeat(120), 'café', 'constructor', '__proto__']) { const F = await openParts(disk()); await F.need(w); ok('surely not there: ' + w, one.names.includes(w) || F.word(w) === null && F.ready(w), F.word(w)) }
{ const F = await openParts(disk()), w = one.names[one.names.length >> 1].slice(0, 3); await F.need(w); const n = F.near(w); ok('proposals begin alike', n.length > 0 && n.every(x => x.toLowerCase().startsWith(w.toLowerCase())), [w, n.slice(0, 5)]) }
ok('words lie in the order of bytes, not of halves of signs', byKey('a\uffee', 'a\u{1f600}') < 0 && byKey('b', 'a') > 0 && byKey('a', 'ab') < 0);

const w = one.names[one.names.length - 1];
{ const F = await openParts(disk((n, r) => n[0] === 'w' ? { status: 404 } : r)); ok('a part of last week is gone: form', await error(F.need(w)) === 'form' && F.word(w) === undefined) }
{ let broken = true; const F = await openParts(disk((n, r) => { if (n[0] === 'w' && broken) r.bytes[r.bytes.length >> 1] ^= 4; return r })); ok('one changed bit: failed, no number', await error(F.need(w)) === 'failed' && F.word(w) === undefined); broken = false; ok('later it is there again', await error(F.need(w)) === 'none' && !!F.word(w)) }
{ let off = true; const F = await openParts(disk((n, r) => { if (n[0] === 'w' && off) throw Error('no network'); return r })); ok('no network: failed', await error(F.need(w)) === 'failed'); off = false; ok('the network is back', await error(F.need(w)) === 'none') }
{ const F = await openParts(disk((n, r) => n[0] === 'l' ? { status: 404 } : r)), g = Object.keys(one.last)[0] ?? Object.keys(one.still)[0]; ok('only the last lines are missing: the word is there', await error(F.need(g)) === 'form' && !!F.word(g) && F.about(g) === undefined && !F.ready(g)) }
ok('steps missing: form', await error(openParts(disk((n, r) => n[0] === 's' ? { status: 404 } : r))) === 'form');
ok('steps cut off: failed', await error(openParts(disk((n, r) => n[0] === 's' ? { status: 200, bytes: r.bytes.subarray(0, 99) } : r))) === 'failed');
ok('no head: failed', await error(openParts(disk((n, r) => n === 'head.json' ? { status: 404 } : r))) === 'failed');
const head = change => disk((n, r) => { if (n !== 'head.json') return r; const h = JSON.parse(Buffer.from(r.bytes).toString()); change(h); return { status: 200, bytes: new TextEncoder().encode(JSON.stringify(h)) } });
ok('another form', await error(openParts(head(h => h.form = 3))) === 'form');
ok('a page that sends HTML for everything', await error(openParts(async () => ({ status: 200, bytes: new TextEncoder().encode('<!DOCTYPE html>') }))) === 'failed');
console.log(`${words} words, ${looks} looks, ${bad ? bad + ' wrong' : 'all right'}`); process.exit(bad ? 1 : 0);
