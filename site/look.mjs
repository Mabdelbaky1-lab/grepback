// node site/look.mjs SITE [PICTURES] : opens a finished site from an address (127.0.0.1) in Chrome, like a visitor: the first page and every
// project in both languages, on a computer and on a phone, every link and every small page. It ends with 1 when something is wrong, and with 3 when
// only the browser itself broke down or gave no answer: that has happened once in many looks, so the workflow looks a second time then, not a third.
import fs from 'node:fs'; import path from 'node:path'; import { chrome, sleep } from './chrome.mjs'; import { serve } from './serve.mjs';
const [, , folder, pictures = ''] = process.argv, info = JSON.parse(fs.readFileSync(path.join(folder, 'site.json'), 'utf8'));
// A project on GitHub lies below /grepback/, so the trial does it, too: a link to "/" by mistake would be found here.
const way = new URL(info.address).pathname, holder = fs.mkdtempSync(path.join(path.resolve(folder, '..'), 'look-')); let top = holder;
if (way !== '/') { const parts = way.split('/').filter(Boolean); for (const p of parts.slice(0, -1)) { top = path.join(top, p); fs.mkdirSync(top) } fs.symlinkSync(path.resolve(folder), path.join(top, parts.at(-1)), 'junction') }
const s = await serve(way === '/' ? folder : holder, 0, way), at = s.address + way.slice(1), real = u => u.startsWith(info.address) ? at + u.slice(info.address.length) : u;
let bad = 0, looks = 0, gone_ = false; const ok = (what, yes, seen) => { looks++; if (!yes) { bad++; console.log('WRONG  ' + what + ': ' + JSON.stringify(seen)) } else if (!/^quiet /.test(what)) console.log('ok     ' + what) };
const all = (d, f = d) => fs.readdirSync(d, { withFileTypes: true }).flatMap(e => e.isDirectory() ? all(path.join(d, e.name), f) : [path.relative(f, path.join(d, e.name)).split(path.sep).join('/')]);
const c = await chrome(), shot = async (n, full) => { if (pictures) await c.picture(path.join(pictures, n + '.png'), full) };
const story = "document.getElementById('story').textContent", ready = "document.documentElement.dataset.ready==='2'";
const fine = async what => { const wide = await c.js('document.documentElement.scrollWidth-innerWidth'); ok(what + ': fits the width, no error, nothing from another place', wide <= 1 && !c.faults().length && c.asked().every(u => u.startsWith(s.address) || /^(data|blob|about):/.test(u)), [wide, c.faults(), c.asked().filter(u => !u.startsWith(s.address) && !u.startsWith('data:'))]) };
try {
  // Every link of every written page leads to a file of this site or to GitHub.
  const files = new Set(all(folder)), web = [...files].filter(f => f.endsWith('.html')), lost = [], pics = [];
  for (const f of web) {
    const text = fs.readFileSync(path.join(folder, f), 'utf8').replace(/<script[^]*?<\/script>/g, ''), base = info.address + f.split('/').map(encodeURIComponent).join('/');
    for (const m of text.matchAll(/\s(?:href|src|srcset)="([^"]*)"|content="(https?:[^"]*)"|content="0; url=([^"]*)"/g)) {
      const u = new URL((m[1] ?? m[2] ?? m[3]).replace(/&amp;/g, '&'), base); if (u.protocol === 'data:' || u.href.startsWith('https://github.com/')) continue;
      const to = decodeURIComponent(u.pathname.slice(way.length)), file = to === '' || to.endsWith('/') ? to + 'index.html' : to; if (!u.href.startsWith(info.address) || !files.has(file)) lost.push(f + ' -> ' + u.href);
      if (/\.png$/.test(file)) pics.push(file);
    }
    for (const x of ['og:title', 'og:description', 'og:image', 'og:url']) if (f !== '404.html' && !new RegExp(`property="${x}" content="[^"]+"`).test(text)) lost.push(f + ' has no ' + x);
  }
  ok(`${web.length} pages: every link leads somewhere, and each one shows a title and a picture as a link`, !lost.length, lost.slice(0, 8));
  const large = pics.filter(f => fs.statSync(path.join(folder, f)).size > 600000); ok('no picture of a link is larger than 600 KB', !large.length, large);
  for (const lang of ['', 'ar/']) for (const [w, h, dark] of [[1440, 900, false], [390, 844, false], [1440, 900, true]]) {
    await c.open(at + lang, { w, h, dark }); await c.js('document.fonts.ready.then(()=>1)'); await c.js("Promise.all([...document.images].map(i=>{i.loading='eager';return i.decode().catch(()=>{})})).then(()=>1)"); const name = `first page ${lang ? 'Arabic' : 'English'} ${w}${dark ? ' dark' : ''}`;
    ok(name + ': shows its pictures and projects', await c.js(`[...document.images].every(i=>i.naturalWidth>0)&&document.querySelectorAll('.projects li').length===${info.projects.length}&&document.documentElement.dir==='${lang ? 'rtl' : 'ltr'}'`), await c.js('document.body.innerText.slice(0,300)')); await fine(name); await shot('first-' + (lang ? 'ar' : 'en') + '-' + w + (dark ? '-dark' : ''), true);
  }
  for (const p of info.projects) for (const lang of ['', 'ar/']) {
    const name = p.title + (lang ? ' in Arabic' : '');
    for (const [w, h] of [[1440, 900], [390, 844]]) {
      await c.call('Network.clearBrowserCache'); const came = await c.open(`${at}${p.name}/${lang}`, { w, h, until: ready, most: 60000 }); const kb = Math.round(c.bytes() / 1024);
      ok(`${name} ${w}: the first view needs at most 1,500 KB (${kb})`, kb <= 1500, kb);
      ok(`${name} ${w}: a story and a shape`, came && (await c.js(story)).length > 9 && await c.js("document.querySelectorAll('.ground path').length>0"), [came, await c.js('document.body.innerText.slice(0,300)'), c.faults()]);
      ok(name + ' ' + w + ': says that it is independent, and names the licence', await c.js(`document.body.innerText.includes(TEXTS['${lang ? 'ar' : 'en'}']['p.notice'])`), 0);
      // The small pictures are drawn when a person comes near them.
      const drawn = await c.js("(async()=>{const a=[...document.querySelectorAll('#look li')];for(const x of a){x.scrollIntoView({block:'center'});for(let k=0;k<100&&!x.querySelector('path');k++)await new Promise(r=>setTimeout(r,50))}const n=a.filter(x=>!x.querySelector('path')).length;scrollTo(0,0);return[a.length,n]})()"); ok(`${name} ${w}: all ${drawn[0]} small pictures are drawn`, !drawn[1], drawn);
      await fine(name + ' ' + w); await shot(`${p.name}-${lang ? 'ar' : 'en'}-${w}`, w === 390);
    }
    // What one more word costs, for each word that the page brings up.
    { await c.call('Network.clearBrowserCache'); await c.open(`${at}${p.name}/${lang}`, { until: ready, most: 60000 }); let most = [0, '']; for (const link of p.all) { const ws = new URLSearchParams(link.slice(1)).getAll('w'), before = c.bytes(); await c.js(`location.hash=${JSON.stringify(link)}`); await c.until(`${JSON.stringify(ws)}.every(w=>[...document.querySelectorAll('.field input')].some(i=>i.value===w))&&!document.querySelector('.field.wait')&&${story}.length>9`, 20000); await sleep(120); const kb = Math.round((c.bytes() - before) / 1024 / ws.length); if (kb > most[0]) most = [kb, ws.join(' ')] }
      ok(`${name}: one more word needs at most 400 KB (${most[0]}: ${most[1]}; ${p.all.length} tried)`, most[0] <= 400, most) }
    // A link to another word, and a small page that sends a person on to it.
    const w = p.words[0]; await c.open(`${at}${p.name}/${lang}#w=${encodeURIComponent(w)}`, { until: ready }); ok(`${name}: a link to ${w}`, await c.until(`${story}.includes(${JSON.stringify(w)})`, 8000), await c.js(story));
  }
  const small = [...files].filter(f => /\/w\/[^/]+\/index\.html$/.test(f)); let gone = [];
  for (const f of small) { const to = at + f.split('/').slice(0, -1).map(encodeURIComponent).join('/') + '/', want = f.replace(/w\/[^/]+\/index\.html$/, ''); await c.open(to, { until: `!location.pathname.includes('/w/')&&${ready}`, most: 12000 }); const here = await c.js('decodeURIComponent(location.pathname)+location.hash'); if (!here.startsWith(way + want + '#w=') || (await c.js(story)).length < 10 || c.faults().length) gone.push([f, here, c.faults()]) }
  ok(`${small.length} small pages send a person on to the word`, !gone.length, gone.slice(0, 4));
  await c.open(at + 'nothing/here', {}); ok('a wrong address: a page in both languages, with a way back', await c.js(`document.querySelectorAll('.button').length===2&&[...document.querySelectorAll('.button')].every(a=>a.href.startsWith(${JSON.stringify(at)}))`) && s.asked.some(a => a[0] === 404 && a[1].endsWith('nothing/here')), await c.js('document.body.innerText.slice(0,200)')); await shot('404');
  await sleep(100); const none = s.asked.filter(a => a[0] >= 400 && !a[1].endsWith('nothing/here')); ok('every file that was asked for was there', !none.length, none.slice(0, 5));
} catch (e) { gone_ = /broke down|no answer|Chrome is gone/.test(e.message); ok('no step broke off', false, e.stack) }
await c.close(); s.close(); if (way !== '/') { fs.unlinkSync(path.join(top, way.split('/').filter(Boolean).at(-1))) } for (let d = top; d.startsWith(holder); d = path.dirname(d)) fs.rmdirSync(d);
console.log(`${looks} looks, ${bad ? bad + ' wrong' : 'all right'}`); process.exit(bad ? gone_ && bad === 1 ? 3 : 1 : 0);
