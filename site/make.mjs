// Makes the site with the ready pages. No library. .github/workflows/pages.yml runs it once a week; it does the same on any computer:
//   node site/make.mjs names [--due] [NAME ...]  the projects that are switched on, as JSON for GitHub. --due: only those whose turn it is
//   node site/make.mjs page NAME PAGES         one project: fetches its history, makes PAGES/NAME, and proves it. Wrong: nothing is left there
//   node site/make.mjs site PAGES OUT [--seen] all together: first page, letters, map. A project that is missing in PAGES keeps its page
//                                              of last week, taken from the address. --seen: only what the owner has looked at
// GREPBACK the program (target/release/grepback), PROJECTS (site/projects.json), SOURCES a folder with NAME.git, ADDRESS of the site,
// LAST address of the site of last week ("none": there was none), ONLY the names of the projects of a trial, also of those that are switched off. Then: node site/look.mjs OUT, and node site/serve.mjs OUT to see it.
import { execFileSync } from 'node:child_process'; import crypto from 'node:crypto'; import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
import { chrome } from './chrome.mjs'; import { serve } from './serve.mjs';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), at = (...p) => path.join(root, ...p), env = process.env;
const [command, ...rest] = process.argv.slice(2);
const program = path.resolve(env.GREPBACK || at('target/release/grepback')), sources = path.resolve(env.SOURCES || at('lab/sources')), work = at('lab/site-work');
const [account, project] = (env.GITHUB_REPOSITORY || 'Mabdelbaky1-lab/grepback').split('/');
const address = (env.ADDRESS || `https://${account.toLowerCase()}.github.io/${project}/`).replace(/\/*$/, '/'), last = env.LAST === 'none' ? '' : (env.LAST || address).replace(/\/*$/, '/');
const code = `https://github.com/${account}/${project}`;
const projects = JSON.parse(fs.readFileSync(path.resolve(env.PROJECTS || at('site/projects.json')), 'utf8')).projects;
env.XDG_CACHE_HOME ||= at('lab/cache'); // the lists of words stay in this folder, not in the home folder
const stop = why => { throw Error(why) };
for (const p of projects) if (!/^[a-z0-9][a-z0-9-]*$/.test(p.name) || ['ar', 'w', 'look'].includes(p.name) || !p.url.startsWith('https://github.com/')) stop('a name or an address in the list of projects is not allowed: ' + p.name);
const run = (what, args, more = {}) => execFileSync(what, args, { stdio: ['ignore', 'inherit', 'inherit'], ...more });
const say = (...l) => { console.log(...l); if (env.GITHUB_STEP_SUMMARY) fs.appendFileSync(env.GITHUB_STEP_SUMMARY, l.join(' ') + '\n\n') };
const step = (what, work) => { const t = Date.now(); console.log('--- ' + what); work(); console.log(`    ${((Date.now() - t) / 1000).toFixed(1)} s`) };
const put = (file, text) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text) };
const sum = b => crypto.createHash('sha256').update(b).digest('hex');
const all = (dir, from = dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? all(path.join(dir, e.name), from) : [path.relative(from, path.join(dir, e.name)).split(path.sep).join('/')]).sort();

// ---- texts: those of the page, and a few of our own
const csv = file => { const rows = [[]]; let cell = '', quoted = false; const s = fs.readFileSync(file, 'utf8'); for (let i = 0; i < s.length; i++) { const c = s[i]; if (quoted) { if (c === '"' && s[i + 1] === '"') { cell += '"'; i++ } else if (c === '"') quoted = false; else cell += c } else if (c === '"') quoted = true; else if (c === ',' || c === '\n') { rows.at(-1).push(cell); cell = ''; if (c === '\n') rows.push([]) } else if (c !== '\r') cell += c } return rows.filter(r => r.length === 4).slice(1) };
const T = { en: {}, ar: {} }; for (const f of ['web/texts.csv', 'site/texts.csv']) for (const [k, en, ar] of csv(at(f))) { T.en[k] = en; T.ar[k] = ar }
const html = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const t = (lang, key, o = {}) => { const s = T[lang][key] ?? stop('there is no text ' + key); return s.replace(/\{(\w+)\}/g, (m, k) => o[k] === undefined ? m : o[k]) };
// A word or a name keeps its own direction inside of an Arabic sentence.
const own = s => `<bdi>${html(s)}</bdi>`, plain = (lang, s) => lang === 'ar' ? `\u2068${s}\u2069` : s;
const loc = { en: 'en-GB', ar: 'ar-SA-u-ca-gregory-nu-latn' };
const day = (lang, d, o = { day: 'numeric', month: 'long', year: 'numeric' }) => new Intl.DateTimeFormat(loc[lang], { ...o, timeZone: 'UTC' }).format(new Date(d + 'T00:00:00Z'));
const count = (lang, n, all) => { const f = x => new Intl.NumberFormat(loc[lang]).format(x), one = t(lang, 'ch.' + new Intl.PluralRules(lang).select(n), { n: f(n) }); return all ? t(lang, 'facts.all', { n: one, all: f(all) }) : one };
const other = { en: 'ar', ar: 'en' }, below = { en: '', ar: 'ar/' }, dir = { en: 'ltr', ar: 'rtl' };
/** What a link to a page shows in other programs. */
const tags = (lang, { title, text, page, picture, alt }) => `<link rel="canonical" href="${html(page[lang])}"><link rel="alternate" hreflang="en" href="${html(page.en)}"><link rel="alternate" hreflang="ar" href="${html(page.ar)}">
<meta property="og:type" content="website"><meta property="og:site_name" content="Grepback"><meta property="og:locale" content="${lang === 'ar' ? 'ar_SA' : 'en_GB'}"><meta property="og:title" content="${html(title)}"><meta property="og:description" content="${html(text)}"><meta property="og:url" content="${html(page[lang])}"><meta property="og:image" content="${html(picture)}"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="${html(alt)}"><meta name="twitter:card" content="summary_large_image">`;
const both = p => ({ en: address + p, ar: address + p.replace(/^([a-z0-9-]*\/?)/, (m, a) => a + 'ar/') });
// `dated`: the page can say when the first of two words will be gone. Else the link shows their numbers.
const query = (ws, dated) => '#' + ws.map(w => 'w=' + encodeURIComponent(w)).join('&') + (dated ? '&gone=' : '');

// ---- one project
const split = l => l.split(' ').filter(Boolean);
function lines(p) { const f = at('samples', p.name + '.tsv'); return fs.existsSync(f) ? fs.readFileSync(f, 'utf8').split('\n').filter(l => l.trim()).map(l => l.split('\t')) : [] }
async function page(p, pages) {
  const git = path.join(sources, p.name + '.git'), done = path.resolve(pages, p.name), made = path.join(work, p.name);
  if (fs.existsSync(done)) stop(done + ' is there already');
  fs.rmSync(made, { recursive: true, force: true }); fs.mkdirSync(work, { recursive: true }); fs.mkdirSync(sources, { recursive: true });
  // The main line, and all versions: many projects make theirs on a branch beside it, and those tags do not come by themselves.
  if (!fs.existsSync(git)) step('the history', () => { run('git', ['clone', '-q', '--bare', '--single-branch', p.url, git]); run('git', ['-C', git, 'fetch', '-q', '--tags', p.url]) });
  const not = p.not.flatMap(x => ['--not', x]), tales = lines(p), tsv = at('samples', p.name + '.tsv');
  const options = [...not, '--public', '--licence', p.licence, '--title', p.title, '--url', p.url, ...(tales.length ? ['--tales', tsv] : []), ...p.start.flatMap(w => [w])];
  // The same page twice: in parts for the web, and as one file, whose numbers are compared with the list and with git. The one file is
  // made only for that. It gets every word that the parts have, however large it becomes: a very large one is no page for a browser any more,
  // only the packed words.
  step('the page in parts', () => run(program, ['-C', git, '--page', made + '/', ...options, ...(p.least ? ['--least', String(p.least)] : [])]));
  const head = JSON.parse(fs.readFileSync(path.join(made, 'head.json'), 'utf8')), size = all(made).reduce((n, f) => n + fs.statSync(path.join(made, f)).size, 0), large = size > 60e6;
  if (size > 300e6) stop(`the page has ${Math.round(size / 1e6)} MB, and 300 are allowed. Raise "least" in the list of projects`);
  const one = path.join(work, p.name + (large ? '.page' : '.html')); step('the page as one file', () => run(program, ['-C', git, '--page', one, ...options, '--least', String(head.min_peak), '--most', '2000000000']));
  const same = path.join(work, p.name + (process.platform === 'win32' ? '.cmd' : '.sh')); fs.writeFileSync(same, `#!/bin/sh\nexec '${program.replace(/'/g, "'\\''")}' "$@" ${not.map(x => `'${x.replace(/'/g, "'\\''")}'`).join(' ')}\n`, { mode: 0o755 });
  step('every word against the list', () => run(process.execPath, [...(large ? ['--max-old-space-size=12000'] : []), at('proof/page.js'), same, git, one]));
  step('the parts against the one file', () => run('python3', ['-I', at('tools/parts.py'), 'compare', one, made]));
  // A page about somebody else's project: no message, no line, and it says whose project it is not.
  const { openParts, unpack } = new Function(['reader.js', 'parts.js'].map(f => fs.readFileSync(at('web', f), 'utf8')).join('') + ';return{openParts,unpack}')();
  const part = n => fs.readFileSync(path.join(made, n)), book = await openParts(async n => fs.existsSync(path.join(made, n)) ? { status: 200, bytes: new Uint8Array(part(n)) } : { status: 404 });
  if (!head.public || head.licence !== p.licence) stop('the page does not say that it is public');
  if (book.changes.some(c => c[2])) stop('a public page holds messages');
  for (const [, f, from, n] of head.last_blocks) if (Object.keys(JSON.parse(Buffer.from(await unpack(part(head.files[f] + '.bin').subarray(from, from + n))).toString()).last).length) stop('a public page holds lines of code');
  if (p.start.some(w => !head.start.includes(w))) stop('a word of the start is not in the page: ' + p.start.join(' '));
  const there = new Set(); for (const w of new Set([...head.start, ...tales.map(l => l[0]), ...p.words].flatMap(split))) { await book.need(w); if (book.word(w)) there.add(w) }
  const known = ws => ws.length && ws.every(w => there.has(w));
  const lost = [...tales.map(l => l[0]), ...p.words].filter(l => !known(split(l))); if (lost.length) say(`${p.title}: not in the history, so left out: ${lost.join(', ')}`);
  // The words that the page itself brings up, once more against git alone (git grep): at their height, at their end, today, and at some other changes.
  step('the words with a story against git', () => run('python3', ['-I', at('proof/against_git.py'), program, git, '--steps', '8', '--tip', head.tip, ...not, '--grep', ...there]));
  fs.rmSync(one);
  const nothing = p.not.filter(x => !head.left.some(l => l[1] === 'asked' && l[0].replace(/\/$/, '') === x)); if (nothing.length) say(`${p.title}: these paths of "not" name nothing: ${nothing.join(', ')}`);
  // What stands in the lists of the page and is also a part of the name of an author, in small letters. Many such words are ordinary ones, so
  // somebody reads this line before the page is published.
  const parts = new Set(execFileSync('git', ['-C', git, 'log', '--format=%an', head.tip], { maxBuffer: 2 ** 30 }).toString().toLowerCase().split(/[^\p{L}]+/u).filter(w => w.length > 2));
  const listed = new Set([...head.start, ...tales.flatMap(l => split(l[0])), ...p.words.flatMap(split), ...head.since.flatMap(x => [...x[2], ...x[4]].map(y => y[0]))]);
  say(`${p.title}: ${listed.size} words stand in its lists. Also a part of an author's name: ${[...listed].filter(w => parts.has(w.toLowerCase())).join(', ') || 'none'}`);
  // Small pages: the words of the start, of the sentences, and more.
  const small = new Map(); for (const l of [head.start.join(' '), ...head.tales.map(x => x.w.join(' ')), ...p.words]) { const ws = split(l); if (!known(ws)) continue; let s = ws.join('-'); while ([...small.keys()].some(k => k.toLowerCase() === s.toLowerCase() && small.get(k).join() !== ws.join())) s += '-2'; small.set(s, ws) }
  const server = await serve(work), c = await chrome(), made_ = [];
  try {
    for (const lang of ['en', 'ar']) {
      const ready = "document.documentElement.dataset.ready==='2'"; if (!await c.open(`${server.address}${p.name}/${below[lang]}`, { until: ready, most: 60000 })) stop('the page did not open: ' + c.faults().join(' '));
      for (const [s, ws] of small) {
        await c.js(`location.hash=${JSON.stringify(query(ws))}`);
        const told = "document.getElementById('story').textContent"; if (!await c.until(`${JSON.stringify(ws)}.every(w=>[...document.querySelectorAll('.field input')].some(i=>i.value===w))&&${told}.length>9&&!document.querySelector('.field.wait')`, 20000)) stop(`${ws.join(' ')} was not drawn`);
        const dated = await c.js(`window.grepbackDated(${JSON.stringify(ws)})`); if (dated) await c.js(`location.hash=${JSON.stringify(query(ws, dated))}`);
        // What a link shows: the sentence of the story, when there is one, and what the page says of the words.
        await c.js('new Promise(r=>setTimeout(r,250))'); const tale = head.tales.find(x => x.w.join() === ws.join()), text = [(tale?.[lang] || '').split(/(?<=\.)\s+/).filter(x => !x.includes('{')).join(' '), await c.js(told)].filter(Boolean).join(' ').replace(/\s+/g, ' ').trim(), picture = Buffer.from((await c.js(`window.grepbackCard(${JSON.stringify(ws)})`)).split(',')[1], 'base64');
        if (picture.readUInt32BE(16) !== 1200 || picture.readUInt32BE(20) !== 630) stop('a picture has another size than 1200 x 630');
        const [w, v, x] = ws, to = `${p.name}/${below[lang]}w/${s}/`, title = t(lang, 'word.title' + (ws.length > 1 ? ws.length : ''), { w: plain(lang, w), v: plain(lang, v), x: plain(lang, x), p: plain(lang, p.title) });
        const web = `${p.name}/${below[lang]}w/${encodeURIComponent(s)}/`, o = { title, text, page: { en: `${address}${p.name}/w/${encodeURIComponent(s)}/`, ar: `${address}${p.name}/ar/w/${encodeURIComponent(s)}/` }, picture: address + web + 'card.png', alt: text };
        // The first one stands on the first page, too, and there it follows the light or dark setting.
        const media = value => c.call('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value }] });
        if (s === [...small.keys()][0]) { await media('dark'); put(path.join(work, to, 'dark.png'), Buffer.from((await c.js(`window.grepbackCard(${JSON.stringify(ws)})`)).split(',')[1], 'base64')); await media('light') }
        put(path.join(work, to, 'card.png'), picture); put(path.join(work, to, 'index.html'), leaf(lang, o, '../../' + query(ws, dated))); if (lang === 'en') made_.push({ slug: s, words: ws, dated });
      }
      if (c.faults().length) stop('errors in the page: ' + c.faults().join(' '));
      // The large page itself, when somebody sends a link to it.
      const notice = '<div id="notice">', f = path.join(made, below[lang], 'index.html'), text = fs.readFileSync(f, 'utf8'), first = [...small.keys()][0]; if (text.split('</title>').length !== 2 || text.split(notice).length !== 2) stop('the page has another form than expected');
      const o = { title: t(lang, 'page.title', { p: plain(lang, p.title) }), text: t(lang, 'lead'), page: { en: `${address}${p.name}/`, ar: `${address}${p.name}/ar/` }, picture: `${address}${p.name}/${below[lang]}w/${encodeURIComponent(first)}/card.png`, alt: first };
      fs.writeFileSync(f, text.replace('</title>', () => '</title>\n' + tags(lang, o)).replace(notice, () => notice + (p.note ? `<p class="dim public">${html(p.note[lang])}</p>` : '')));
    }
  } finally { await c.close(); server.close() }
  const files = Object.fromEntries(all(made).map(f => { const b = fs.readFileSync(path.join(made, f)); return [f, [b.length, sum(b)]] }));
  put(path.join(made, 'files.json'), JSON.stringify({ name: p.name, title: p.title, url: p.url, made: new Date().toISOString().slice(0, 10), tip: head.tip, steps: head.steps, all_changes: head.all_changes, from: head.from, to: head.to, small: made_, files }) + '\n');
  fs.mkdirSync(path.resolve(pages), { recursive: true }); fs.renameSync(made, done);
  const kb = Math.round(Object.values(files).reduce((n, f) => n + f[0], 0) / 1024), headKb = Math.round(files['head.json'][0] / 1024);
  say(`${p.title}: ${head.steps} changes, ${head.words} words, ${small.size} small pages in two languages, ${kb} KB, head.json ${headKb} KB. Its proof is right.`);
}
/** A small page with a title and a picture of its own. A person is sent on at once; a program that shows links reads the head. */
const leaf = (lang, o, to) => `<!DOCTYPE html>
<html lang="${lang}" dir="${dir[lang]}">
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta http-equiv="refresh" content="0; url=${html(to)}">
<title>${html(o.title)} - Grepback</title><meta name="description" content="${html(o.text)}">
${tags(lang, o)}
<link rel="icon" href="data:,">
<style>:root{color-scheme:light dark}body{margin:0 auto;padding:32px 20px;max-width:960px;font:18px/1.5 Georgia,"Geeza Pro",serif}img{width:100%;height:auto}</style>
<h1>${html(o.title)}</h1><p>${html(o.text)}</p><p><a href="${html(to)}">${html(t(lang, 'word.go'))}</a></p>
<img src="card.png" width="1200" height="630" alt="">
</html>
`;

// ---- all together
const old_ = async (p, f, times = 3) => { // one file of the page that is on the web now. A network may fail once: then it is asked again
  try { const r = await fetch(`${last}${p.name}/${f.split('/').map(encodeURIComponent).join('/')}`, { signal: AbortSignal.timeout(60000) }); if (r.ok) return Buffer.from(await r.arrayBuffer()); if (r.status < 500 || times < 2) return null } catch (e) { if (times < 2) throw e }
  await new Promise(r => setTimeout(r, 2000)); return old_(p, f, times - 1) };
// A page with "every": "month" is made anew when the one on the web is four weeks old, or when there is none yet. So a month in which it fails
// is made good on the next Monday. In between the one that is there stays. 27 days, because the last one can have been ready a day later.
const old = made => (Date.now() - Date.parse(made)) / 864e5 >= 27 || !Date.parse(made);
const due = async p => { if (p.every !== 'month' || !last) return true; const list = await old_(p, 'files.json').catch(() => null); return !list || old(JSON.parse(list).made) };
async function keep(p, to) { // the page of last week, file by file, each one compared with its checksum
  const get = f => old_(p, f);
  const list = last && await get('files.json').catch(() => null); if (!list) return null;
  const page = JSON.parse(list), names = Object.entries(page.files || {}); if (page.name !== p.name || names.some(([f]) => f.startsWith('/') || f.split('/').some(x => x === '..' || x === '') || f.includes('\\'))) stop('the page of last week has a list that is not allowed: ' + p.name);
  // Eight at a time: a large project has a thousand files.
  await Promise.all(Array.from({ length: 8 }, async () => { for (let x; x = names.pop();) { const [f, [size, hash]] = x, b = await get(f); if (!b || b.length !== size || sum(b) !== hash) stop(`the page of last week is not whole: ${p.name}/${f}`); put(path.join(to, f), b) } }));
  put(path.join(to, 'files.json'), list); return page;
}
async function site(pages, out, seen) {
  if (fs.existsSync(out) && fs.readdirSync(out).length) stop(out + ' is not empty');
  const shown = [], only = split(env.ONLY || '');
  for (const p of projects.filter(p => only.length ? only.includes(p.name) : p.on)) {
    if (seen && !p.looked_at) { say(`${p.title}: not published, because nobody has looked at it yet (looked_at in site/projects.json)`); continue }
    const from = path.join(pages, p.name), to = path.join(out, p.name); let m = null;
    if (fs.existsSync(path.join(from, 'files.json'))) {
      m = JSON.parse(fs.readFileSync(path.join(from, 'files.json'), 'utf8')); const mine = all(from).filter(f => f !== 'files.json');
      if (mine.join() !== Object.keys(m.files).sort().join() || mine.some(f => sum(fs.readFileSync(path.join(from, f))) !== m.files[f][1])) stop(`${p.name}: a file is not as it was when it was proved`);
      fs.cpSync(from, to, { recursive: true });
    } else { m = await keep(p, to); say(m && p.every === 'month' && !old(m.made) ? `${p.title}: made every four weeks. The page of ${m.made} stays.` : m ? `${p.title}: NEW PAGE FAILED. The page of ${m.made} stays.` : `${p.title}: NEW PAGE FAILED, and there is none of last week. It is left out.`) }
    if (m) shown.push({ ...p, ...m, files: undefined });
  }
  if (!shown.length) stop('there is no page to show');
  for (const f of ['alyamama-latin.woff2', 'alyamama-arabic.woff2', 'OFL.txt']) { fs.mkdirSync(path.join(out, 'letters'), { recursive: true }); fs.copyFileSync(at('web/fonts', f), path.join(out, 'letters', f)) }
  for (const f of ['style.css', 'icon-180.png', 'link-en.png', 'link-ar.png']) fs.copyFileSync(at('site/look', f), path.join(out, f)); fs.copyFileSync(at('web/sign.svg'), path.join(out, 'sign.svg'));
  for (const lang of ['en', 'ar']) { put(path.join(out, below[lang], 'index.html'), home(lang, shown)) }
  put(path.join(out, '404.html'), none());
  const map = [both(''), ...shown.flatMap(p => [both(p.name + '/'), ...p.small.map(s => ({ en: `${address}${p.name}/w/${encodeURIComponent(s.slug)}/`, ar: `${address}${p.name}/ar/w/${encodeURIComponent(s.slug)}/` }))])].flatMap(x => [x.en, x.ar]);
  put(path.join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${map.map(u => `<url><loc>${html(u)}</loc></url>`).join('\n')}\n</urlset>\n`);
  put(path.join(out, 'site.json'), JSON.stringify({ address, made: new Date().toISOString().slice(0, 10), projects: shown.map(p => ({ name: p.name, title: p.title, made: p.made, tip: p.tip, words: p.small.at(-1).words, small: p.small.length, all: p.small.map(s => query(s.words, s.dated)) })) }) + '\n');
  const list = all(out), mb = list.reduce((n, f) => n + fs.statSync(path.join(out, f)).size, 0) / 1e6; if (mb > 900) stop(`the site has ${Math.round(mb)} MB, and GitHub takes 1,000 at most`);
  say(`The site: ${shown.map(p => p.title).join(', ')}; ${list.length} files, ${mb.toFixed(1)} MB`);
}
const frame = (lang, up, title, more, body) => `<!DOCTYPE html>
<html lang="${lang}" dir="${dir[lang]}">
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'">
<title>${html(title)}</title><meta name="referrer" content="no-referrer">
${more}<link rel="icon" href="${up}sign.svg" type="image/svg+xml"><link rel="apple-touch-icon" href="${up}icon-180.png"><link rel="stylesheet" href="${up}style.css">
${body}
</html>
`;
function home(lang, shown) {
  const up = lang === 'ar' ? '../' : '', year = { month: 'short', year: 'numeric' }, to = p => `${up}${p.name}/${below[lang]}`;
  const row = (p, i) => { const first = p.small[0];
    return `<li><a class="picture" href="${to(p)}" tabindex="-1" aria-hidden="true"><picture><source media="(prefers-color-scheme:dark)" srcset="${to(p)}w/${encodeURIComponent(first.slug)}/dark.png"><img src="${to(p)}w/${encodeURIComponent(first.slug)}/card.png" width="1200" height="630" alt=""${i > 1 ? ' loading="lazy"' : ''}></picture></a>
<div><h2><a href="${to(p)}">${own(p.title)}</a></h2>
<p class="facts">${t(lang, day(lang, p.from, year) === day(lang, p.to, year) ? 'facts1' : 'facts', { n: count(lang, p.steps, p.all_changes), a: day(lang, p.from, year), b: day(lang, p.to, year) })}</p>
<p class="open"><a href="${to(p)}">${t(lang, 'home.open', { p: own(p.title) })}</a></p>
<p class="words"><span>${t(lang, 'home.for')}</span> ${p.small.slice(0, 6).map(s => `<a href="${to(p)}${html(query(s.words, s.dated))}">${s.words.map(own).join(' / ')}</a>`).join(' ')}</p>
<p class="dim">${t(lang, 'home.day', { d: day(lang, p.made), c: `<a href="${html(p.url)}/commit/${html(p.tip)}"><bdi class="code">${html(p.tip.slice(0, 7))}</bdi></a>` })} ${t(lang, 'p.licence', { l: own(p.licence) })}</p></div></li>` };
  const text = t(lang, 'home.lead'), o = { title: t(lang, 'home.title'), text, page: both(''), picture: `${address}link-${lang}.png`, alt: t(lang, 'home.h1') };
  return frame(lang, up, t(lang, 'home.title'), `<meta name="description" content="${html(text)}">\n${tags(lang, o)}\n`, `<header><a class="home" href="./"><img src="${up}sign.svg" width="28" height="28" alt=""><span>Grepback</span></a><a class="lang" href="${lang === 'ar' ? '../' : 'ar/'}" hreflang="${other[lang]}" lang="${other[lang]}">${t(lang, 'lang')}</a></header>
<main><div class="top"><h1>${t(lang, 'home.h1')}</h1><p>${text}</p></div>
<ul class="projects">
${shown.map(row).join('\n')}
</ul>
<section><h2>${t(lang, 'home.own')}</h2><p>${t(lang, 'own.lead')}</p><dl><dt>grepback useEffect</dt><dd>${t(lang, 'own.a')}</dd><dt>grepback getUser --why</dt><dd>${t(lang, 'own.b')}</dd><dt>grepback getUser --to fetchUser</dt><dd>${t(lang, 'own.c')}</dd><dt>grepback --new v2.1</dt><dd>${t(lang, 'own.d')}</dd></dl>
<p><a class="button" href="${code}">${t(lang, 'home.get')}</a></p></section></main>
<footer><p>${t(lang, 'home.names')}</p><p>${t(lang, 'hash')}</p><p>${t(lang, 'foot')}</p></footer>`);
}
// GitHub shows this page for every wrong address, however deep it lies, so its links need the whole way.
const none = () => { const up = new URL(address).pathname; return frame('en', up, T.en['none.title'], '<meta name="robots" content="noindex">\n', `<header><a class="home" href="${up}"><img src="${up}sign.svg" width="28" height="28" alt=""><span>Grepback</span></a></header>
<main>${['en', 'ar'].map(l => `<div class="top" lang="${l}" dir="${dir[l]}"><h1>${t(l, 'none.title')}</h1><p>${t(l, 'none.lead')}</p><p><a class="button" href="${up}${below[l]}">Grepback</a></p></div>`).join('\n')}</main>`) };

const find = n => projects.find(p => p.name === n) || stop('no project has the name ' + n);
try {
  if (command === 'names') { const names = rest.filter(n => n !== '--due'), out = []; for (const p of names.length ? names.map(find) : projects.filter(p => p.on)) if (!rest.includes('--due') || await due(p)) out.push(p.name); console.log(JSON.stringify(out)) }
  else if (command === 'page' && rest.length === 2) await page(find(rest[0]), path.resolve(rest[1]));
  else if (command === 'site' && rest.length >= 2) await site(path.resolve(rest[0]), path.resolve(rest[1]), rest.includes('--seen'));
  else { console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(0, 8).join('\n')); process.exit(2) }
} catch (e) { say('WRONG: ' + e.message); process.exit(1) }
