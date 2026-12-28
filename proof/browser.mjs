// One way to use two browsers like a person, for the proofs of the page: real keys, real clicks, pictures.
//   const b = await browser('chrome' | 'safari' | PATH_OF_A_CHROME, FOLDER)
// chrome: Google Chrome without a window, from its usual places or from the variable CHROME. safari: Safari's engine on this Mac, proof/safari.swift. Nobody sees a window of either.
import { spawn, execFileSync } from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
const PLACES = ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/usr/bin/google-chrome'];
export const sleep = t => new Promise(r => setTimeout(r, t));
export async function browser(kind, folder) {
  fs.mkdirSync(folder, { recursive: true }); const b = kind === 'safari' ? await safari(folder) : await chrome(kind === 'chrome' ? process.env.CHROME || PLACES.find(f => fs.existsSync(f)) || PLACES[0] : kind, folder);
  const say = JSON.stringify;
  /* an expression that gives an element, or a place on the page */
  b.place = async e => { const r = await b.js(`(()=>{const e=${e};if(!e)return null;e.scrollIntoView({block:'nearest'});const r=e.getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]})()`); if (!r) throw Error('nothing to click: ' + e); return r };
  b.click = async (e, rest = 380) => { const [x, y] = Array.isArray(e) ? e : await b.place(e); await b.press(x, y); await sleep(rest) };
  b.button = t => `[...document.querySelectorAll('button')].find(b=>b.textContent===${say(t)})`;
  b.until = async (e, most = 6000) => { for (const end = Date.now() + most; Date.now() < end; await sleep(25)) if (await b.js(`!!(${e})`).catch(() => false)) return true; return false };
  /* opens a page of Grepback and waits until it is ready, or until it says why not */
  b.go = async (url, o = {}) => { await b.open(url, { w: 1440, h: 900, ...o }); await b.until("document.documentElement.dataset.ready==='2'||document.body?.classList.contains('failed')", 8000); await sleep(120) };
  return b;
}
async function chrome(program, folder) {
  const prof = path.resolve(folder, 'profile'); fs.rmSync(prof, { recursive: true, force: true });
  const ch = spawn(program, ['--headless=new', '--disable-gpu', '--no-first-run', '--hide-scrollbars', '--user-data-dir=' + prof, '--remote-debugging-port=0', '--disable-background-networking', '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  process.on('exit', () => { try { ch.kill() } catch {} });
  const ws = await new Promise(r => { let b = ''; ch.stderr.on('data', d => { b += d; const m = /ws:\/\/\S+/.exec(b); if (m) r(m[0]) }) });
  const tabs = await (await fetch(`http://127.0.0.1:${new URL(ws).port}/json`)).json();
  const s = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl); await new Promise(r => s.onopen = r);
  let id = 0, W = 1440; const wait = new Map(), ev = [];
  s.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { wait.get(d.id)(d); wait.delete(d.id) } else ev.push(d) };
  const c = (method, params = {}) => new Promise((r, j) => { const i = ++id; wait.set(i, d => d.error ? j(Error(method + ' ' + JSON.stringify(d.error))) : r(d.result)); s.send(JSON.stringify({ id: i, method, params })) });
  for (const x of ['Page', 'Runtime', 'Log', 'Network']) await c(x + '.enable');
  await c('Emulation.setFocusEmulationEnabled', { enabled: true });
  await c('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: path.resolve(folder) }).catch(() => {});
  const mouse = (type, x, y) => c('Input.dispatchMouseEvent', { type, x, y, ...(type === 'mouseMoved' ? {} : { button: 'left', clickCount: 1 }) });
  return {
    name: 'chrome', c,
    async open(url, o) { W = o.w; await c('Emulation.setDeviceMetricsOverride', { width: o.w, height: o.h, deviceScaleFactor: 1, mobile: o.w < 700 }); await c('Emulation.setTouchEmulationEnabled', { enabled: o.w < 700 }); await c('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: o.dark ? 'dark' : 'light' }] }); await c('Page.navigate', { url: 'about:blank' }); await sleep(50); await c('Page.navigate', { url }) },
    async js(e) { const r = await c('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails).slice(0, 600)); return r.result.value },
    async key(k, o = {}) { const code = { ArrowUp: 38, ArrowDown: 40, Tab: 9, Enter: 13, Home: 36, End: 35, Escape: 27, Backspace: 8 }[k]; await c('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: code, modifiers: o.shift ? 8 : 0 }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code }); await sleep(40) },
    async type(t, rest = 320) { for (const x of t) { await c('Input.dispatchKeyEvent', { type: 'keyDown', text: x, key: x, unmodifiedText: x }); await c('Input.dispatchKeyEvent', { type: 'keyUp', key: x }); await sleep(25) } await sleep(rest) },
    move: (x, y) => mouse('mouseMoved', x, y),
    async press(x, y) { await mouse('mouseMoved', x, y); await mouse('mousePressed', x, y); await mouse('mouseReleased', x, y) },
    async shot(file, full) { const p = { format: 'png', captureBeyondViewport: !!full }; if (full) { const m = (await c('Page.getLayoutMetrics')).cssContentSize; p.clip = { x: 0, y: 0, width: W, height: Math.min(m.height, 6000), scale: 1 } } fs.writeFileSync(file, Buffer.from((await c('Page.captureScreenshot', p)).data, 'base64')) },
    /* errors of the page, and what it asked for in the network */
    async seen() { const o = []; for (const e of ev) { if (e.method === 'Runtime.exceptionThrown') o.push('error: ' + JSON.stringify(e.params.exceptionDetails).slice(0, 400)); if (e.method === 'Log.entryAdded' && e.params.entry.level === 'error') o.push('error: ' + e.params.entry.text); if (e.method === 'Network.requestWillBeSent' && !/^(file|data|blob|about):/.test(e.params.request.url)) o.push('asked for: ' + e.params.request.url) } ev.length = 0; return o },
    async close() { s.close(); ch.kill(); await sleep(300); fs.rmSync(prof, { recursive: true, force: true }) },
  };
}
async function safari(folder) {
  const here = path.dirname(fileURLToPath(import.meta.url)), source = path.join(here, 'safari.swift'), program = path.join(here, '../lab/safari');
  if (!fs.existsSync(program) || fs.statSync(program).mtimeMs < fs.statSync(source).mtimeMs) { fs.mkdirSync(path.dirname(program), { recursive: true }); execFileSync('swiftc', ['-O', source, '-o', program], { stdio: ['ignore', 'inherit', 'inherit'] }) }
  const p = spawn(program, [], { stdio: ['pipe', 'pipe', 'ignore'] }); process.on('exit', () => { try { p.kill() } catch {} });
  let id = 0, rest = '', old = []; const wait = new Map();
  p.on('exit', n => { for (const f of wait.values()) f({ error: 'the browser is gone (' + n + ')' }) });
  p.stdout.on('data', d => { rest += d; const l = rest.split('\n'); rest = l.pop(); for (const x of l) { const a = JSON.parse(x); wait.get(a.id)?.(a); wait.delete(a.id) } });
  const run = (what, o = {}) => new Promise((r, j) => { const i = ++id; wait.set(i, a => a.error ? j(Error(what + ': ' + a.error)) : r(a.value)); p.stdin.write(JSON.stringify({ id: i, do: what, ...o }) + '\n') });
  const seen = async () => old.push(...await run('seen').catch(() => []));
  await run('saved', { folder: path.resolve(folder) });
  return {
    name: 'safari',
    async open(url, o) { await seen(); await run('open', { url, ...o }) },
    js: code => run('js', { code }),
    key: (key, o = {}) => run('key', { key, ...o }),
    async type(text, pause = 320) { await run('type', { text }); await sleep(pause) },
    move: (x, y) => run('move', { x, y }), press: (x, y) => run('click', { x, y }),
    shot: file => run('shot', { file: path.resolve(file) }),
    async seen() { await seen(); const o = old; old = []; return o },
    async close() { p.stdin.end(); await sleep(100); p.kill() },
  };
}
