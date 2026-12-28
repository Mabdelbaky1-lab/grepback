// node proof/person.mjs PAGE.html OUT_FOLDER [SMALL_PAGES] [CHROME] : uses the page like a person, with real keys and real clicks, and
// takes pictures. SMALL_PAGES: the folder that proof/small_pages.sh made; each page in it is opened, too.
// The page of python-stdnum is expected. It ends with 1 when something is not as it should be.
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path'; import { pathToFileURL } from 'node:url';
const [, , file, out, small = '', chrome = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'] = process.argv;
const url = pathToFileURL(path.resolve(file)).href, prof = path.resolve(out, 'profile');
fs.mkdirSync(out, { recursive: true }); fs.rmSync(prof, { recursive: true, force: true });
const ch = spawn(chrome, ['--headless=new', '--disable-gpu', '--no-first-run', '--hide-scrollbars', '--user-data-dir=' + prof, '--remote-debugging-port=0', '--disable-background-networking', '--host-resolver-rules=MAP * ~NOTFOUND', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
process.on('exit', () => { try { ch.kill() } catch {} }); setTimeout(() => { console.log('too long'); process.exit(1) }, 220000).unref();
const ws = await new Promise(r => { let b = ''; ch.stderr.on('data', d => { b += d; const m = /ws:\/\/\S+/.exec(b); if (m) r(m[0]) }) });
const tabs = await (await fetch(`http://127.0.0.1:${new URL(ws).port}/json`)).json();
const s = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl); await new Promise(r => s.onopen = r);
let id = 0, bad = 0, looks = 0; const wait = new Map(), ev = [];
s.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { wait.get(d.id)(d); wait.delete(d.id) } else ev.push(d) };
const c = (method, params = {}) => new Promise((r, j) => { const i = ++id; wait.set(i, d => d.error ? j(Error(method + ' ' + JSON.stringify(d.error))) : r(d.result)); s.send(JSON.stringify({ id: i, method, params })) });
const sleep = t => new Promise(r => setTimeout(r, t));
for (const x of ['Page', 'Runtime', 'Log', 'Network']) await c(x + '.enable');
await c('Emulation.setFocusEmulationEnabled', { enabled: true });
await c('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: path.resolve(out) }).catch(() => {});
const js = async e => { const r = await c('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails).slice(0, 600)); return r.result.value };
const ok = (what, yes, seen) => { looks++; console.log((yes ? 'ok    ' : 'WRONG ') + what + (yes ? '' : ': ' + JSON.stringify(seen))); if (!yes) bad++ };
let W = 1440, Hh = 900, page = url;
const open = async (q, o = {}) => { W = o.w || 1440; Hh = o.h || 900; await c('Emulation.setDeviceMetricsOverride', { width: W, height: Hh, deviceScaleFactor: 1, mobile: W < 700 }); await c('Emulation.setTouchEmulationEnabled', { enabled: W < 700 }); await c('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: o.dark ? 'dark' : 'light' }] }); await c('Page.navigate', { url: 'about:blank' }); await sleep(50); await c('Page.navigate', { url: page + q }); for (let k = 0; k < 100; k++) { await sleep(40); if (await js("document.documentElement.dataset.ready==='2'||document.body?.classList.contains('failed')")) break } await sleep(120) };
const key = async (k, o = {}) => { const code = { ArrowUp: 38, ArrowDown: 40, Tab: 9, Enter: 13, Home: 36, End: 35, Escape: 27, Backspace: 8 }[k]; await c('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: code, modifiers: o.shift ? 8 : 0 }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code }); await sleep(40) };
const type = async t => { for (const x of t) { await c('Input.dispatchKeyEvent', { type: 'keyDown', text: x, key: x, unmodifiedText: x }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: x }); await sleep(25) } await sleep(320) };
const at = async e => { const r = await js(`(()=>{const e=${e};if(!e)return null;e.scrollIntoView({block:'nearest'});const r=e.getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]})()`); if (!r) throw Error('nothing to click: ' + e); return r };
const click = async e => { const [x, y] = Array.isArray(e) ? e : await at(e); await c('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }); await c('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 }); await c('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 }); await sleep(380) };
const story = () => js("document.getElementById('story').textContent"), hash = () => js('decodeURIComponent(location.hash)');
const button = t => `[...document.querySelectorAll('button')].find(b=>b.textContent===${JSON.stringify(t)})`;
const shot = async (n, full) => { const wide = await js('document.documentElement.scrollWidth'); ok(n + ' fits the width', wide <= W + 1, wide); const p = { format: 'png', captureBeyondViewport: !!full }; if (full) { const m = (await c('Page.getLayoutMetrics')).cssContentSize; p.clip = { x: 0, y: 0, width: W, height: Math.min(m.height, 6000), scale: 1 } } fs.writeFileSync(path.join(out, n + '.png'), Buffer.from((await c('Page.captureScreenshot', p)).data, 'base64')) };

const save = async n => { const f = path.join(out, 'Boston.png'); fs.rmSync(f, { force: true }); await click("document.getElementById('save')"); await sleep(900); ok('the picture is saved: ' + n, fs.existsSync(f), fs.readdirSync(out)); if (fs.existsSync(f)) fs.renameSync(f, path.join(out, 'boston-' + n + '.png')) };
await open('?lang=en');
ok('starts with Boston', /Boston was here for 15 years and 9 months, at most 526 times/.test(await story()), await story());
ok('says that it still stands in a file that is not counted', /still stands 3 times in files that are not counted, for example in stdnum\/oui.dat/.test(await js("document.querySelector('.side').textContent")), await story());
await shot('01-start');
await type('http'); ok('typing takes the place of the old word', /^http came on/.test(await story()), await story()); await shot('02-typed');
ok('the word stands in the address', (await hash()) === '#w=http', await hash());
await click(button('Put another word beside it')); await type('https'); ok('two words', /http is here 5\d times, https 1,\d\d\d times/.test(await story()), await story()); await shot('03-two-words');
await click("document.querySelectorAll('.drop')[1]"); await click("document.querySelector('.field input')"); await type('donwl');
ok('half a word shows the whole one in a pale tone', /No whole word is written like that.*donwload/.test(await story()), await story()); await shot('04-half-a-word');
await key('Tab'); await sleep(300); ok('Tab takes it', /^donwload was here for 10 years/.test(await story()), await story()); await shot('05-taken');
await click("document.querySelector('.field input')"); await type('zebra'); ok('never is not said, because something was left out', /^zebra was not found in the files that this page counts/.test(await story()) && /Not looked at: files and folders that are not counted \(4\), side branches/.test(await js("document.querySelector('.side').textContent")), await js("document.querySelector('.side').textContent")); await shot('06-never');
await click("document.querySelector('.field input')"); await type('raise ValueError('); ok('more than a word: it does not say "never"', /single words only/.test(await story()) && !/never/.test(await story()), await story()); await shot('07-text');
await click("document.querySelector('.field input')"); await type('q7ZpL2mX9vRt4KsW8nYb'); ok('like a key: it does not say "never"', /cannot say/.test(await story()), await story());
await click("document.querySelector('.field input')"); await key('Backspace'); await sleep(300); ok('empty field', /^Type a word/.test(await story()), await story()); await shot('08-empty');
await click("document.querySelectorAll('.gallery a')[1]"); ok('a small picture opens the pair', /No date: it is becoming more/.test(await story()), await story()); await sleep(250); await shot('09-pair');
await open('?lang=en');
{ const [x, y] = await at("document.querySelector('.catch')"); await c('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 460, y: 700 }); await sleep(150); ok('the pointer cuts the layers', await js("document.querySelector('.ground').classList.contains('cutting')"), [x, y]); await shot('10-cut');
  await click([460, 700]); await click(button('Newer change')); ok('newer change', await js("/Boston|times/.test(document.querySelector('.cut .say').textContent)"), 0); await shot('11-newer') }
await c('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 });
await js("document.querySelector('.catch').focus()"); for (const k of ['ArrowUp', 'ArrowDown', 'ArrowDown']) await key(k); { const v = await js("document.querySelector('.catch').getAttribute('aria-valuetext')"); ok('arrow keys go from change to change', /2026: 526 times/.test(v), v) }
await click("document.querySelector('summary')"); ok('the list of changes', await js("document.querySelectorAll('#table tbody tr').length") === 279, 0);
await save('en');
ok('no link into the own disk is offered', await js("document.getElementById('copy').hidden&&document.getElementById('hash').hidden"), 0);
await shot('12-whole-page', true);
await click("[...document.querySelectorAll('#gone button')].find(b=>b.textContent==='Fifth')"); ok('a word of the list', /^Fifth was here/.test(await story()), await story());
await click("[...document.querySelectorAll('#last .chips button')][0]"); ok('what came in the same change', /Fifth is here|gnu/.test(await story()), await story()); await shot('13-same-change');
await click("document.getElementById('lang')"); await sleep(900); ok('Arabic, with the same words', await js("document.documentElement.dir==='rtl'") && /w=Fifth&w=gnu/.test(await hash()), await hash()); await shot('14-arabic');
await open('?lang=ar'); await type('isdigit'); await shot('15-arabic-typed'); await open('?lang=ar#w=zebra'); await shot('16-arabic-never'); await open('?lang=ar#w=raise%20ValueError('); await shot('17-arabic-text');
await open('?lang=ar', { w: 390, h: 844 }); await shot('18-phone-ar'); await shot('19-phone-ar-whole', true);
await open('?lang=en', { w: 390, h: 844 }); await shot('20-phone-en'); await click(button('Put another word beside it')); await type('USA'); await shot('21-phone-two');
await open('?lang=en', { w: 390, h: 844 }); ok('a phone shows a field, and words to tap', await js("getComputedStyle(document.querySelector('.pen')).display==='block'&&document.querySelectorAll('.tries button').length===3"), 0); await click("document.querySelector('.tries button')"); ok('a tap takes the word', /^TODO/.test(await story()), await story()); await shot('21-phone-tapped');
await open('?lang=en', { dark: true }); await shot('22-dark'); await save('en-dark'); await open('?lang=ar', { dark: true }); await save('ar-dark'); await open('?lang=ar'); await save('ar'); await open('?lang=ar#w=isdigit&w=isdigits&gone=', { dark: true }); await shot('23-dark-ar-pair');
await open('?lang=en', { w: 1024, h: 768 }); await shot('24-small-window'); await open('?lang=en', { w: 1920, h: 1080 }); await shot('25-large');
if (small) {
  const base = url, side = () => js("document.querySelector('.side').textContent");
  for (const f of fs.readdirSync(small).filter(f => f.endsWith('.html'))) for (const lang of ['en', 'ar']) for (const w of [1440, 390]) {
    page = pathToFileURL(path.resolve(small, f)).href; await open('?lang=' + lang, { w, h: 844 });
    ok(`${f} ${lang} ${w}`, await js("document.documentElement.dataset.ready==='2'&&document.getElementById('story').textContent.length>9&&document.querySelectorAll('.ground path').length>0"), await js('document.body.innerText.slice(0,200)'));
    if (w === 390 || lang === 'en') await shot(`small-${f.slice(0, -5)}-${lang}-${w}`);
  }
  const at = async (f, h) => { page = pathToFileURL(path.resolve(small, f + '.html')).href; await open('?lang=en' + h) };
  await at('one', ''); ok('1 change, not 1 changes', /^1 change, 1 January 2020$/.test(await js("document.getElementById('facts').textContent")), await js("document.getElementById('facts').textContent"));
  await at('one', '#w=zebra'); ok('never is said when it is certain', /^zebra was never here/.test(await story()), await story());
  await at('asleep', '#w=oldName&w=newName&gone='); ok('asleep: no date', /^No date: this page ends on 1 December 2015/.test(await story()), await story());
  await at('awake', '#w=oldName&w=newName&gone='); ok('awake: a date', /12 left. If it goes on/.test(await story()), await story());
  await at('future', ''); ok('a clock that runs ahead is named', /a clock was wrong/.test(await js("document.getElementById('notice').textContent")) && !/2099/.test(await js('document.body.innerText')), 0);
  await at('left', '#w=libfoo'); ok('left out: not "never"', !/never/.test(await story()) && /not counted \(1\)/.test(await side()), await side());
  await at('left', '#w=sunshine4867'); ok('a password: not "never"', /cannot say/.test(await story()), await story());
  await at('left', '#w=caf%C3%A9'); ok('the same letters in other signs', /written with other signs/.test(await story()), await story());
  await at('branch', '#w=bar'); ok('on a branch: not "never"', !/never/.test(await story()) && /side branches/.test(await side()), await side());
  page = base;
}
for (const e of ev) { if (e.method === 'Runtime.exceptionThrown') ok('no error', false, JSON.stringify(e.params.exceptionDetails).slice(0, 400)); if (e.method === 'Log.entryAdded' && e.params.entry.level === 'error') ok('no error', false, e.params.entry.text); if (e.method === 'Network.requestWillBeSent' && !/^(file|data|blob|about):/.test(e.params.request.url)) ok('nothing is fetched', false, e.params.request.url) }
s.close(); ch.kill(); await sleep(300); fs.rmSync(prof, { recursive: true, force: true }); console.log(looks + ' looks, ' + (bad ? bad + ' wrong' : 'all right')); process.exit(bad ? 1 : 0);
