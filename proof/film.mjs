// node proof/film.mjs PAGE.html OUT_FOLDER [CHROME] : films the page of python-stdnum, 15 seconds without sound, once in each
// language: OUT_FOLDER/film-en.gif and film-ar.gif, and all pictures with their times in OUT_FOLDER/en and ar.
// The page is used with real keys and a real pointer, and shown as fast as it is: nothing is cut out or made faster.
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path'; import zlib from 'node:zlib'; import { pathToFileURL } from 'node:url';
const [, , file, out, chrome = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'] = process.argv;
const W = 960, H = 680, BAR = 70, TOP = 326, SAY = {
  en: ['Type any word.', 'Its whole life: 15 years, up to 526 times.', 'Then one change took out all of them.', 'Why? The message, and the last lines.', 'See the life of any word in your project'],
  ar: ['اكتب أي كلمة.', 'سيرتها كاملة: 15 سنة، حتى 526 مرة.', 'ثم حذفها كلها تغيير واحد.', 'لماذا؟ وصف التغيير وآخر الأسطر.', 'شاهد سيرة أي كلمة في مشروعك'] };
const sleep = t => new Promise(r => setTimeout(r, t)), prof = path.resolve(out, 'profile');
fs.mkdirSync(out, { recursive: true }); fs.rmSync(prof, { recursive: true, force: true });
const ch = spawn(chrome, ['--headless=new', '--disable-gpu', '--no-first-run', '--hide-scrollbars', '--force-color-profile=srgb', '--user-data-dir=' + prof, '--remote-debugging-port=0', '--disable-background-networking', '--host-resolver-rules=MAP * ~NOTFOUND', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
process.on('exit', () => { try { ch.kill() } catch {} }); setTimeout(() => { console.log('too long'); process.exit(1) }, 200000).unref();
const ws = await new Promise(r => { let b = ''; ch.stderr.on('data', d => { b += d; const m = /ws:\/\/\S+/.exec(b); if (m) r(m[0]) }) });
const tabs = await (await fetch(`http://127.0.0.1:${new URL(ws).port}/json`)).json();
const s = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl); await new Promise(r => s.onopen = r);
let id = 0, film = null; const wait = new Map();
const c = (method, params = {}) => new Promise((r, j) => { const i = ++id; wait.set(i, d => d.error ? j(Error(method + ' ' + JSON.stringify(d.error))) : r(d.result)); s.send(JSON.stringify({ id: i, method, params })) });
s.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { wait.get(d.id)(d); wait.delete(d.id) } else if (d.method === 'Page.screencastFrame') { film?.push([d.params.metadata.timestamp, Buffer.from(d.params.data, 'base64')]); c('Page.screencastFrameAck', { sessionId: d.params.sessionId }).catch(() => {}) } };
const js = async e => { const r = await c('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails).slice(0, 600)); return r.result.value };
await c('Page.enable'); await c('Runtime.enable'); await c('Emulation.setFocusEmulationEnabled', { enabled: true });
await c('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'light' }] });

for (const lang of ['en', 'ar']) {
  const say = SAY[lang];
  await c('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  await c('Page.navigate', { url: 'about:blank' }); await sleep(50); await c('Page.navigate', { url: pathToFileURL(path.resolve(file)).href + '?lang=' + lang + '#w=Boston' });
  for (let k = 0; k < 100 && !await js("document.documentElement.dataset.ready==='2'"); k++) await sleep(50);
  // The line below the picture belongs to the film, not to the page.
  await js(`(()=>{const e=document.createElement('div');e.id='film';e.style.cssText='position:fixed;z-index:99;inset:auto 0 0 0;height:${BAR}px;display:flex;align-items:center;justify-content:center;background:#2b1c47;color:#f7e9b9;font-size:27px;font-weight:700';document.body.append(e);document.body.style.paddingBottom='${BAR}px'})()`);
  // The whole shape has to fit above that line, so the layers are a little flatter than on a normal screen,
  // and they do not move when the sentence beside the word gets longer.
  await js(`(()=>{const e=document.createElement('style');e.textContent='.stage{grid-template-rows:'+(${TOP}-document.getElementById('stage').getBoundingClientRect().top)+'px auto!important}.ground{height:${H - BAR - TOP}px!important;min-height:0!important}';document.head.append(e);dispatchEvent(new Event('resize'))})()`);
  const line = k => js(`document.getElementById('film').textContent=${JSON.stringify(say[k])}`);
  const press = async t => { await c('Input.dispatchKeyEvent', { type: 'keyDown', text: t, key: t, unmodifiedText: t }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: t }) };
  const start = async () => { film = []; await c('Page.startScreencast', { format: 'png', everyNthFrame: 1 }) };
  await js("(()=>{const i=document.querySelector('.field input');i.focus();i.select()})()");
  await c('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Backspace' });
  await line(0); await sleep(500); await start(); const zero = Date.now(), until = async t => { const w = zero + t * 1000 - Date.now(); if (w > 0) await sleep(w) };
  await until(1.2); for (const [k, x] of [...'Boston'].entries()) { await until(1.2 + k * .3); await press(x) }
  await until(3.4); await line(1);
  // The pointer goes up along the shape, to the day on which it ends.
  const at = await js("(()=>{const g=document.querySelector('.catch').getBoundingClientRect(),o=[...document.querySelectorAll('.ground svg path')].map(p=>p.getBoundingClientRect()).filter(r=>r.width>40).sort((a,b)=>b.height-a.height)[0];return{x:o.x+o.width/2,top:o.y,low:Math.min(o.bottom,g.bottom)}})()");
  await until(5.6); const low = Math.min(at.low, H - BAR - 30);
  for (let k = 0; k <= 16; k++) { await until(5.6 + k * .1); await c('Input.dispatchMouseEvent', { type: 'mouseMoved', x: at.x, y: low + (at.top - 3 - low) * k / 16 }) }
  // A click takes the nearest change of this word.
  for (const type of ['mousePressed', 'mouseReleased']) await c('Input.dispatchMouseEvent', { type, x: at.x, y: at.top, button: 'left', clickCount: 1 });
  await line(2); await until(10);
  await c('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 2, y: 2 }); await line(3);
  const far = await js("(()=>{const r=document.getElementById('last').getBoundingClientRect();return Math.max(0,r.top+scrollY-20)})()");
  for (let k = 1; k <= 10; k++) { await until(10 + k * .06); await js(`scrollTo(0,${Math.round(far * (1 - (1 - k / 10) ** 3))})`) }
  await until(13);
  await js(`(()=>{const e=document.getElementById('film'),g=document.querySelector('.home svg').cloneNode(true);e.style.height='100%';e.style.flexDirection='column';e.style.gap='18px';e.textContent='';g.style.cssText='width:120px;height:120px';const a=(t,s)=>{const x=document.createElement('div');x.textContent=t;x.style.cssText=s;e.append(x)};e.append(g);a('Grepback','font-size:58px;line-height:1');a(${JSON.stringify(say[4])},'font-size:26px;font-weight:500');a('grepback Boston','direction:ltr;font:20px ui-monospace,Menlo,monospace;background:#1d1230;padding:10px 20px;border-radius:8px')})()`);
  await until(15); await c('Page.stopScreencast'); const end = Date.now(); await sleep(100);
  const all = film, first = all[0][0]; film = null;
  const dir = path.join(out, lang); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir);
  // [name, seconds since the start]; the last line is the end.
  const times = all.map(([t], k) => [String(k).padStart(4, '0') + '.png', +(t - first).toFixed(3)]);
  all.forEach(([, b], k) => fs.writeFileSync(path.join(dir, times[k][0]), b));
  const long = (end - zero) / 1000; fs.writeFileSync(path.join(dir, 'times.json'), JSON.stringify({ pictures: times, end: long }));
  const g = gif(all.map(([, b]) => pixels(b)), times.map(x => x[1]), long), name = path.join(out, `film-${lang}.gif`);
  fs.writeFileSync(name, g); console.log(`${name}: ${all.length} pictures, ${long.toFixed(1)} s, ${(g.length / 1e6).toFixed(2)} MB`);
}
process.exit(0);

// ---- a picture of Chrome (PNG, 8 bits, RGB or RGBA) as numbers 0xRRGGBB
function pixels(b) {
  const w = b.readUInt32BE(16), h = b.readUInt32BE(20), n = b[25] === 6 ? 4 : 3; let at = 8; const parts = [];
  while (at < b.length) { const l = b.readUInt32BE(at); if (b.toString('latin1', at + 4, at + 8) === 'IDAT') parts.push(b.subarray(at + 8, at + 8 + l)); at += l + 12 }
  const d = zlib.inflateSync(Buffer.concat(parts)), row = w * n, p = new Uint8Array(row * h), px = new Uint32Array(w * h);
  for (let y = 0; y < h; y++) { const f = d[y * (row + 1)], o = y * row;
    for (let x = 0; x < row; x++) { const v = d[y * (row + 1) + 1 + x], a = x >= n ? p[o + x - n] : 0, u = y ? p[o + x - row] : 0, q = x >= n && y ? p[o + x - row - n] : 0;
      let k = 0; if (f === 1) k = a; else if (f === 2) k = u; else if (f === 3) k = (a + u) >> 1; else if (f === 4) { const e = a + u - q, i = Math.abs(e - a), j = Math.abs(e - u), l = Math.abs(e - q); k = i <= j && i <= l ? a : j <= l ? u : q }
      p[o + x] = v + k } }
  for (let k = 0; k < w * h; k++) px[k] = p[k * n] << 16 | p[k * n + 1] << 8 | p[k * n + 2];
  return { w, h, px };
}
// ---- one GIF: 255 colors for the whole film, each picture only where it changed
function gif(pics, times, end) {
  const { w, h } = pics[0], many = new Map(); for (const { px } of pics) for (const x of px) many.set(x, (many.get(x) || 0) + 1);
  const sorted = [...many].sort((a, b) => b[1] - a[1]).map(x => x[0]), far = (a, b) => { const r = (a >> 16) - (b >> 16), g = (a >> 8 & 255) - (b >> 8 & 255), l = (a & 255) - (b & 255); return 2 * r * r + 4 * g * g + 3 * l * l };
  // The most used colors that are not nearly the same as one that is taken already.
  let pal = []; for (let near = 40; ; near *= 1.6) { pal = []; for (const x of sorted) if (pal.every(p => far(p, x) >= near)) { pal.push(x); if (pal.length > 255) break } if (pal.length <= 255) break }
  const to = new Map(sorted.map(x => { let best = 0, d = Infinity; pal.forEach((p, k) => { const e = far(p, x); if (e < d) { d = e; best = k } }); return [x, best] }));
  const out = [], u16 = n => out.push(n & 255, n >> 8 & 255), NONE = 255;
  out.push(...Buffer.from('GIF89a')); u16(w); u16(h); out.push(0xF7, 0, 0); for (let k = 0; k < 256; k++) { const p = pal[k] ?? 0; out.push(p >> 16, p >> 8 & 255, p & 255) }
  out.push(0x21, 0xFF, 11, ...Buffer.from('NETSCAPE2.0'), 3, 1, 0, 0, 0);
  let old = null, cs = 0; const chunks = [Buffer.from(out)]; out.length = 0;
  pics.forEach(({ px }, k) => {
    const next = Math.round(100 * (times[k + 1] ?? end)); if (next - cs < 2) return; // two pictures at the same moment
    const now = Uint8Array.from(px, x => to.get(x)); let x0 = w, y0 = h, x1 = -1, y1 = -1;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (!old || old[y * w + x] !== now[y * w + x]) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y }
    if (x1 < 0) x0 = y0 = x1 = y1 = 0;
    const box = new Uint8Array((x1 - x0 + 1) * (y1 - y0 + 1)); let i = 0;
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) box[i++] = old && old[y * w + x] === now[y * w + x] ? NONE : now[y * w + x];
    out.push(0x21, 0xF9, 4, 4 | 1); u16(next - cs); out.push(NONE, 0, 0x2C); u16(x0); u16(y0); u16(x1 - x0 + 1); u16(y1 - y0 + 1); out.push(0, 8);
    chunks.push(Buffer.from(out)); out.length = 0; const data = lzw(box);
    for (let a = 0; a < data.length; a += 255) { const part = data.subarray(a, a + 255); chunks.push(Buffer.from([part.length]), part) } chunks.push(Buffer.from([0]));
    old = now; cs = next;
  });
  chunks.push(Buffer.from([0x3B])); return Buffer.concat(chunks);
}
function lzw(px) {
  const out = []; let bits = 0, have = 0, size = 9, next = 258, dict = new Map();
  const put = v => { bits |= v << have; have += size; while (have >= 8) { out.push(bits & 255); bits >>>= 8; have -= 8 } };
  put(256); let cur = px[0];
  for (let k = 1; k < px.length; k++) { const key = cur << 8 | px[k], found = dict.get(key);
    if (found !== undefined) { cur = found; continue }
    put(cur); if (next < 4096) { dict.set(key, next++); if (next > 1 << size && size < 12) size++ } else { put(256); dict = new Map(); size = 9; next = 258 }
    cur = px[k] }
  put(cur); put(257); if (have) out.push(bits & 255); return Buffer.from(out);
}
