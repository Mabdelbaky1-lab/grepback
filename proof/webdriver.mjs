// node proof/webdriver.mjs BROWSER PAGE.html FOLDER [SITE] : uses the page of python-stdnum in a real Firefox, Safari, Edge or Chrome, with
// real keys and clicks, through the driver that comes with the browser. No library. SITE: a finished site (site/make.mjs); its first
// project is opened, too. BROWSER: firefox, safari, edge, chrome, or trial (proof/driver.mjs). It ends with 1 when something is wrong.
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import net from 'node:net'; import path from 'node:path'; import { serve } from '../site/serve.mjs'; import { sleep } from '../site/chrome.mjs';
const [, , name, page, out, site = ''] = process.argv, env = process.env, exe = process.platform === 'win32' ? '.exe' : '';
const port = await new Promise(r => { const s = net.createServer().listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)) }) });
const in_ = (dir, file) => dir ? path.join(dir, file + exe) : file + exe;
const [program, args, wish] = {
  firefox: () => [in_(env.GECKOWEBDRIVER, 'geckodriver'), ['--port', port], { browserName: 'firefox', 'moz:firefoxOptions': { args: ['-headless'] } }],
  safari: () => ['/usr/bin/safaridriver', ['-p', port], { browserName: 'safari' }],
  edge: () => [in_(env.EDGEWEBDRIVER, 'msedgedriver'), ['--port=' + port], { browserName: 'MicrosoftEdge', 'ms:edgeOptions': { args: ['--headless=new'] } }],
  chrome: () => [in_(env.CHROMEWEBDRIVER, 'chromedriver'), ['--port=' + port], { browserName: 'chrome', 'goog:chromeOptions': { args: ['--headless=new'] } }],
  trial: () => [process.execPath, [new URL('driver.mjs', import.meta.url).pathname, port], { browserName: 'chrome' }],
}[name]();
fs.mkdirSync(out, { recursive: true });
const child = spawn(program, args.map(String), { stdio: ['ignore', 'inherit', 'inherit'] }); child.on('error', e => { console.log('The driver did not start: ' + e.message); process.exit(2) });
process.on('exit', () => { try { child.kill() } catch {} }); setTimeout(() => { console.log('too long'); process.exit(1) }, 200000).unref();
const NAME = 'element-6066-11e4-a52e-4f735466cecf'; let base = `http://127.0.0.1:${port}/session`;
const call = async (method, where, body) => { const r = await fetch(base + where, { method, headers: { 'content-type': 'application/json' }, body: method === 'POST' ? JSON.stringify(body || {}) : undefined }), v = (await r.json()).value; if (!r.ok) throw Error(`${method} ${where}: ${v?.error} ${v?.message}`); return v };
for (let k = 0; ; k++) { try { await fetch(`http://127.0.0.1:${port}/status`); break } catch (e) { if (k > 100) throw e; await sleep(100) } }
const made = await call('POST', '', { capabilities: { alwaysMatch: wish } }); base += '/' + made.sessionId;
console.log(`${made.capabilities.browserName} ${made.capabilities.browserVersion || ''}`);
let bad = 0, looks = 0; const ok = (what, yes, seen) => { looks++; console.log((yes ? 'ok     ' : 'WRONG  ') + what + (yes ? '' : ': ' + JSON.stringify(seen))); if (!yes) bad++ };
const js = (script, ...a) => call('POST', '/execute/sync', { script: 'return (' + script + ')', args: a });
const el = async css => (await call('POST', '/element', { using: 'css selector', value: css }))[NAME];
// Empties the field first: a click into a word that is chosen already only puts the cursor between its letters.
const write = async (css, text) => { await call('POST', `/element/${await el(css)}/clear`); await type(css, text) };
const click = async css => { await call('POST', `/element/${await el(css)}/click`); await sleep(400) };
const type = async (css, text) => { await call('POST', `/element/${await el(css)}/value`, { text }); await sleep(600) };
const text = css => js('(document.querySelector(arguments[0])||{}).textContent', css);
const seen = async (what, want, get) => { let v; for (let k = 0; k < 40; k++) { v = await get(); if (want.test(v)) break; await sleep(100) } ok(what, want.test(v), v) };
const story = (what, want) => seen(what, want, () => text('#story'));
const open = async url => { await call('POST', '/url', { url }); let v; for (let k = 0; k < 200; k++) { v = await js('document.documentElement.dataset.ready||(document.body.classList.contains("failed")?"failed":"")'); if (v === '2' || v === 'failed') break; await sleep(100) } ok('ready: ' + url.replace(/^.*?:\d+/, ''), v === '2', [v, await js('document.body.innerText.slice(0,300)')]) };
const size = (width, height) => call('POST', '/window/rect', { width, height });
const picture = async n => { const wide = await js('document.documentElement.scrollWidth-document.documentElement.clientWidth'); ok(n + ' fits the width', wide <= 1, wide); fs.writeFileSync(path.join(out, `${name}-${n}.png`), Buffer.from(await call('GET', '/screenshot'), 'base64')) };
const field = '.field input';
const s = await serve(path.dirname(path.resolve(page))), at = s.address + path.basename(page); let s2;
try {
  await size(1280, 900); await open(at + '?lang=en');
  await story('the words are unpacked, and the first one is told', /^Boston was here for 15 years and 9 months, at most 526 times/); await picture('start');
  await write(field, 'donwl'); await story('half a word shows the whole one', /No whole word is written like that.*donwload/);
  await type(field, '\uE004'); await story('Tab takes it', /^donwload was here for 10 years/);
  await write(field, 'zebra'); await story('it does not say never', /^zebra was not found in the files that this page counts/);
  ok('the word stands in the address', /#w=zebra$/.test(await js('location.href')), await js('location.href'));
  await open(at + '?lang=en&x=1#w=isdigit&w=isdigits&gone='); await story('two words and no date', /No date: it is becoming more/); await picture('two');
  ok('the shape is drawn', await js("document.querySelectorAll('.ground path').length") >= 2, 0);
  ok('the letters are there', await js("document.fonts.check('800 40px Alyamama')"), 0);
  await open(at + '?lang=ar&x=2'); ok('Arabic runs from right to left', await js('document.documentElement.dir') === 'rtl', 0); await story('Arabic', /^بقيت.*Boston.*526/s); await picture('arabic');
  await size(500, 860); await open(at + '?lang=ar&x=3'); await picture('small-arabic'); ok('a small window shows the pen in the field', await js("getComputedStyle(document.querySelector('.pen')).display") === 'block', 0);
  if (site) {
    s2 = await serve(site); const first = JSON.parse(fs.readFileSync(path.join(site, 'site.json'))).projects[0]; await size(1280, 900);
    for (const lang of ['', 'ar/']) { await open(`${s2.address}${first.name}/${lang}`); await seen('the page in parts tells a story ' + lang, /\S.{20}/s, () => text('#story')); await write(field, first.words.at(-1)); await seen('a typed word ' + lang, new RegExp(first.words.at(-1).replace(/[^\p{L}\p{N}_]/gu, '.')), () => text('#story')); await picture('parts-' + (lang ? 'ar' : 'en')) }
    ok('every file came', !s2.asked.some(a => a[0] >= 400 && !/favicon|apple-touch/.test(a[1])), s2.asked.filter(a => a[0] >= 400));
  }
} catch (e) { ok('no step broke off', false, e.message) }
await call('DELETE', '').catch(() => {}); s.close(); s2?.close(); child.kill();
console.log(`${name}: ${looks} looks, ${bad ? bad + ' wrong' : 'all right'}`); process.exit(bad ? 1 : 0);
