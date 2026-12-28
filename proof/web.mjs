// node proof/web.mjs FOLDER ONE_FILE.html OUT_FOLDER [chrome | safari] [PUBLIC_FOLDER] : the page for the web, as a person meets it.
// A small server on this computer gives the files of FOLDER (made by grepback --page FOLDER/): slowly, not at all, or damaged.
// ONE_FILE is the page of the same project (python-stdnum) as one file: both must say the same. PUBLIC_FOLDER: made with --public.
import fs from 'node:fs'; import path from 'node:path'; import http from 'node:http'; import { gzipSync } from 'node:zlib'; import { pathToFileURL } from 'node:url'; import { browser, sleep } from './browser.mjs';
const [, , folder, one, out, kind = 'chrome', open_ = ''] = process.argv; setTimeout(() => { console.log('too long'); process.exit(1) }, 220000).unref();
let how = () => ({}), asked = []; const TYPE = { html: 'text/html; charset=utf-8', json: 'application/json', woff2: 'font/woff2', bin: 'application/octet-stream' };
const server = http.createServer(async (q, a) => {
  const name = decodeURIComponent(new URL(q.url, 'http://x').pathname), [, root, ...rest] = name.split('/'); let f = path.join({ web: folder, open: open_ }[root.replace(/\d+$/, '')] || '/nowhere', ...rest); if (name.endsWith('/')) f = path.join(f, 'index.html');
  const { wait = 0, status = 200, damage = false, cut = false } = how(path.basename(f)) || {}; await sleep(wait); if (cut) return q.socket.destroy(); if (status !== 200 || !fs.existsSync(f)) { a.writeHead(status === 200 ? 404 : status, { 'cache-control': 'no-store' }); return a.end('<!DOCTYPE html>nothing') }
  let b = fs.readFileSync(f); if (damage) b[b.length >> 1] ^= 4; const end = f.split('.').pop(), small = /html|json/.test(end); if (small) b = gzipSync(b); asked.push([path.basename(f), b.length]);
  a.writeHead(200, { 'content-type': TYPE[end], 'cache-control': 'no-store', ...(small ? { 'content-encoding': 'gzip' } : {}) }); a.end(b);
}); await new Promise(r => server.listen(0, '127.0.0.1', r));
/* a new address for each visit, because a browser keeps the parts that it has */
let visit = 0; const base = (what = 'web') => `http://127.0.0.1:${server.address().port}/${what}${++visit}/`, b = await browser(kind, out), { js, type, click, button } = b; let bad = 0, looks = 0;
const ok = (what, yes, seen) => { looks++; console.log((yes ? 'ok    ' : 'WRONG ') + what + (yes ? '' : ': ' + JSON.stringify(seen ?? null).slice(0, 500))); if (!yes) bad++ };
const story = () => js("document.getElementById('story').textContent"), side = () => js("document.querySelector('.side').textContent"), shot = n => b.shot(path.join(out, n + '.png')), field = "document.querySelector('.field input')";
const shapes = () => js("document.querySelectorAll('.ground svg g:last-child path').length"), sum = () => Math.round(asked.reduce((n, x) => n + x[1], 0) / 1000), lists = () => js("JSON.stringify([...document.querySelectorAll('#new li,#gone li')].map(x=>x.textContent))");
const go = async (q, o, what) => { asked = []; await b.go(base(what) + q, o) };

/* the first picture */
await go(''); ok('starts with Boston', /^Boston was here for 15 years and 9 months, at most 526 times/.test(await story()) && await shapes() === 1, await story());
ok('says that it still stands in a file that is not counted', /still stands 3 times/.test(await side()), await side());
{ const w = asked.filter(x => x[0][0] === 'w'); ok(`the first picture needs one file of words (${sum()} KB: ${asked.map(x => x[0].replace(/-.*\./, '.') + ' ' + Math.round(x[1] / 1000)).join(', ')})`, w.length === 1, asked) }
if (b.name === 'chrome') { const n = await js("new Promise(r=>{let s=0;new PerformanceObserver(l=>l.getEntries().forEach(e=>{if(!e.hadRecentInput)s+=e.value})).observe({type:'layout-shift',buffered:true});setTimeout(()=>r(s),300)})"); ok(`nothing jumps while it loads (${n.toFixed(4)})`, n < 0.02, n) }
await shot('w1-start');
const ofParts = await lists(); await b.go(pathToFileURL(path.resolve(one)).href + '?lang=en'); { const o = await lists(); ok('what came and went: the same as in the one file', o === ofParts && o.length > 200, [o, ofParts]) }

/* before anything is here: the same heights */
how = n => /^(s-|w-)/.test(n) ? { wait: 2500 } : {}; await b.open(base(), { w: 1440, h: 900, early: true }); await b.until("!!document.getElementById('wait')"); await sleep(900);
ok('while it loads, the empty layers and a sentence', /Getting the words ready/.test(await js("document.getElementById('stage').innerText")), await js("document.getElementById('stage').innerHTML.slice(0,300)")); const before = await js("document.querySelector('.ground').getBoundingClientRect().top"); await shot('w2-loading');
await b.until("document.documentElement.dataset.ready==='2'", 12000); const after = await js("document.querySelector('.ground').getBoundingClientRect().top"); ok('the layers stay where they were', Math.abs(before - after) < 1, [before, after]); how = () => ({});

/* a word whose part is on its way */
await go(''); how = n => n[0] === 'w' ? { wait: 1200 } : {}; await click(field, 100); await type('isdigit', 0); await sleep(500);
ok('it says calmly that the part is on its way', /Getting this part/.test(await story()) && await shapes() === 0, await story()); ok('the word stands in its field already', await js(field + '.value') === 'isdigit', 0); await shot('w3-on-its-way');
await b.until("/^isdigit has been here/.test(document.getElementById('story').textContent)"); ok('then it is there', /^isdigit has been here since/.test(await story()) && await shapes() === 1, await story());
how = () => ({}); await click(field, 100); await type('isdigits', 30); ok('a word of a part that is here: at once', /^isdigits was first seen here on/.test(await story()), await story());
await click(field, 100); await type('isdigi'); ok('half a word', /No whole word is written like that.*isdigit/.test(await story()), await story());
await click(field, 100); await type('zebra'); ok('not there, and not "never"', /^zebra was not found/.test(await story()) && /side branches/.test(await side()), await side());
await go('#w=isdigit&w=isdigits&gone='); ok('two words from the address', /No date: it is becoming more/.test(await story()), await story()); await shot('w4-pair');

/* a part that is missing or damaged */
how = n => n[0] === 'w' ? { status: 404 } : {}; await go(''); ok('the part of the first word is missing: a sentence, and the page stands', /do not fit together. Load the page again/.test(await story()) && await js("document.querySelectorAll('.ground .yr').length") > 5, await story()); await shot('w5-missing');
how = n => n[0] === 'w' ? { damage: true } : {}; await go('?1'); ok('a damaged part: a sentence, no number', /did not load. Load the page again/.test(await story()) && await shapes() === 0, await story());
how = () => ({}); await click(field, 100); await type('http'); ok('the next word works again', /^http has been here since the first change/.test(await story()), await story());
how = n => n[0] === 'l' ? { status: 404 } : {}; await go('?2'); ok('only the last lines are missing: the shape is there, and it says so', await shapes() === 1 && /^Boston was here/.test(await story()) && /do not fit together/.test(await side()), await side());
for (const [what, f, want] of [['no head', n => n === 'head.json' ? { status: 404 } : {}, /did not load/], ['no changes', n => n[0] === 's' ? { status: 404 } : {}, /do not fit together/], ['damaged changes', n => n[0] === 's' ? { damage: true } : {}, /did not load/]]) { how = f; await go('?' + what.replace(' ', '')); const t = await js("document.getElementById('stage').innerText"); ok(what + ': a sentence, never an empty page', want.test(t), t) } await shot('w6-no-changes'); how = () => ({});
await b.go(pathToFileURL(path.resolve(folder, 'index.html')).href); ok('opened from the disk: it says what to do', /web server.*grepback --page FILE.html/s.test(await js("document.getElementById('stage').innerText")), await js("document.body.innerText.slice(0,300)")); await sleep(200); await b.seen();

/* somebody in a hurry: buttons directly after the last key, back, load again */
const said = r => b.until(`${r}.test(document.getElementById('story')?.textContent)&&document.documentElement.dataset.ready==='2'`), tap = x => js(x + '.click(),1');
await go(''); await click(field, 60); await type('http', 0); await tap("document.getElementById('lang')"); ok('the other language directly after typing: the same word', await said('/^http موجودة منذ/'), await story());
await click(field, 60); await type('https', 0); await tap("document.getElementById('lang')"); ok('and back directly after typing', await said('/^https was first seen/'), await story());
await js("Object.defineProperty(navigator,'clipboard',{value:{writeText:async x=>{window.copied_=x}}}),1"); await click(field, 60); await type('isdigit', 0); await tap("document.getElementById('copy')"); await sleep(60);
ok('the link copied directly after typing holds the new word', /#w=isdigit$/.test(await js('window.copied_')), await js('window.copied_'));
await said('/^isdigit has been here/'); await sleep(300); await tap("document.querySelector('#gone button')"); await sleep(400); { const w = await js(field + '.value'); ok('a word of a list', w !== 'isdigit' && (await js('location.hash')) === '#w=' + w, w) }
await js('history.back(),1'); ok('back leads to the word before', await said('/^isdigit has been here/') && await js(field + '.value') === 'isdigit', [await story(), await js('location.href')]);
await js('history.forward(),1'); ok('and forward again', await said('/ (was here|has been gone)/'), await story()); await js('history.back(),1'); await said('/^isdigit has been here/');
await click(field, 60); await type('http', 300); await js('location.reload(),1').catch(() => {}); await sleep(400); ok('loaded again: the same word', await said('/^http has been here/'), await story());
await click(field, 60); await type('zebra'); ok('nothing to draw, so there is no picture to save', await js("document.getElementById('save').disabled"), 0); await click(field, 60); await type('http'); ok('and now there is', !await js("document.getElementById('save').disabled"), 0);
await go('#w=isdigit&w=isdigits'); ok('a link with two words', /^In the newest change isdigit is here 8 times, isdigits 379 times/.test(await story()), await story());
/* the plug is pulled while a part is on its way, and put in again */
await go('?3'); how = () => ({ wait: 200, cut: true }); await click(field, 60); await type('isdigit', 0); ok('no network: a sentence, no number', await b.until("/did not load/.test(document.getElementById('story').textContent)", 9000) && (await sleep(400), await shapes()) === 0, await story());
how = () => ({}); await js("dispatchEvent(new Event('online')),1"); ok('the network is back: the word comes by itself', await said('/^isdigit has been here/'), await story()); await b.seen();

/* small pictures, Arabic, the picture for the preview pages */
await go(''); await sleep(500); { const n = asked.filter(x => x[0][0] === 'w').length; await js("document.getElementById('look').scrollIntoView()"); const full = await b.until("[...document.querySelectorAll('#look .say')].every(x=>x.textContent.length>5)"); ok(`the small pictures come when somebody goes there (${n}, then ${asked.filter(x => x[0][0] === 'w').length} files)`, full && n === 1, n); await sleep(300); await shot('w7-gallery') }
await click("document.querySelectorAll('.gallery a')[1]"); ok('a small picture opens the pair with its numbers', /^In the newest change isdigit is here 8 times, isdigits 379 times\.$/.test(await story()), await story());
await click("document.getElementById('lang')", 0); await b.until("document.documentElement.dir==='rtl'&&document.documentElement.dataset.ready==='2'"); ok('Arabic has its own address and keeps the words', await js("/^\\/web\\d+\\/ar\\/$/.test(location.pathname)&&location.hash.includes('isdigits')"), await js('location.href')); await sleep(300); await shot('w8-arabic');
await click("document.getElementById('lang')", 0); await b.until("document.documentElement.dir==='ltr'&&document.documentElement.dataset.ready==='2'"); ok('and back', await js("/^\\/web\\d+\\/$/.test(location.pathname)&&location.hash.includes('isdigits')"), await js('location.href'));
for (const [q, n, ws] of [['', 'en', "['prefecture']"], ['ar/', 'ar', "['http','https']"], ['', 'en3', "['pytest','nosetests','http']"]]) { await go(q); const d = await js(`grepbackCard(${ws})`); ok('the picture for a preview page: ' + n, d.startsWith('data:image/png;base64,') && d.length > 20000, d.slice(0, 80)); fs.writeFileSync(path.join(out, 'card-' + n + '.png'), Buffer.from(d.slice(22), 'base64')) }
ok('no picture of a word that is not there', /not in this page/.test(await js("grepbackCard(['zebra']).then(()=>'a picture',e=>e.message)")), 0);
how = n => n[0] === 'w' ? { wait: 1500 } : {}; await go('', { w: 390, h: 844 }); await click(field, 100); await type('isdigit', 500); ok('a phone says it where one looks', await js("(e=>!!e&&/Getting this part/.test(e.textContent)&&e.getBoundingClientRect().bottom<innerHeight)(document.querySelector('.coming'))"), 0); await shot('w10-phone-waits'); await b.until("/^isdigit has been here/.test(document.getElementById('story').textContent)"); ok('and takes it away', !await js("document.querySelector('.coming')"), 0); how = () => ({});
await go('ar/', { w: 390, h: 844 }); ok('phone', /بقيت Boston هنا/.test(await story()) && await js('document.documentElement.scrollWidth') <= 391, await story()); await shot('w9-phone-ar');

/* a page about a project of somebody else */
if (open_ && fs.existsSync(path.join(open_, 'index.html'))) for (const [q, lang, notice, no] of [['', 'en', /Independent page.*LGPL-2.1/, /no lines of code/], ['ar/', 'ar', /صفحة مستقلة.*LGPL-2.1/, /أسطر الشيفرة/]]) {
  await go(q, {}, 'open'); const t = await js("document.body.innerText"), top = await js("document.querySelector('.public').getBoundingClientRect().bottom<document.querySelector('.ground').getBoundingClientRect().top");
  ok(lang + ': notice and licence above the picture', notice.test(t) && top, t.slice(0, 200)); ok(lang + ': the change instead of the lines', no.test(t) && await js("!document.querySelector('#last pre')&&document.querySelectorAll('#last a').length===1"), 0);
  ok(lang + ': no message, but its change', !/Update LGPL/.test(t) && await js("document.querySelectorAll('.note .msg a').length") >= 2, 0); await shot('x-public-' + lang); await click("document.querySelector('summary')"); ok(lang + ': the list says why there are no messages', await js("document.querySelectorAll('#table .dim').length>0&&document.querySelectorAll('#table td:last-child a').length>200"), 0); await js("document.getElementById('table').scrollIntoView()"); await shot('x-public-list-' + lang);
  await go(q, { w: 390, h: 844 }, 'open'); await shot('x-public-phone-' + lang);
}
const seen = (await b.seen()).filter(x => !/404|asked for: http:\/\/127\.0\.0\.1|in file:/.test(x)); ok('no error, and nothing from elsewhere', !seen.length, seen);
await b.close(); server.close(); console.log(`${b.name}: ${looks} looks, ${bad ? bad + ' wrong' : 'all right'}`); process.exit(bad ? 1 : 0);
