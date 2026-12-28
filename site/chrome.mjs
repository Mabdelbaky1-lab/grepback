// A Chrome without a window, with a profile of its own that is deleted afterwards. No library: it speaks with the browser itself.
// It can reach only the address that is allowed; every other name leads nowhere.
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
const PLACES = [process.env.CHROME, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/usr/bin/google-chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe'];
export const sleep = t => new Promise(r => setTimeout(r, t));
// Asks a program to end and waits until it has. Who does not listen for ten seconds is ended without asking.
export const ended = child => new Promise(r => { if (child.exitCode !== null || child.signalCode !== null) return r(); const t = setTimeout(() => child.kill('SIGKILL'), 10000); child.once('exit', () => { clearTimeout(t); r() }); child.kill() });
// Deletes the profile. The helpers of a browser may still write into it for a moment. If something stays, it stays in the folder for
// temporary files, and that is no reason to throw a finished page away.
export const away = folder => { try { fs.rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }) } catch (e) { console.log(`(not deleted: ${folder}, ${e.code})`) } };
export async function chrome() {
  const program = PLACES.find(p => p && fs.existsSync(p)); if (!program) throw Error('Google Chrome is not here. Name it: CHROME=PATH');
  const profile = fs.mkdtempSync(path.join(process.env.RUNNER_TEMP || os.tmpdir(), 'grepback-chrome-'));
  const child = spawn(program, ['--headless=new', '--disable-gpu', '--no-first-run', '--hide-scrollbars', '--user-data-dir=' + profile, '--remote-debugging-port=0', '--disable-background-networking', '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const end = () => { try { child.kill() } catch {} }; process.on('exit', end);
  const ws = await new Promise((r, j) => { let b = ''; child.stderr.on('data', d => { b += d; const m = /ws:\/\/\S+/.exec(b); if (m) r(m[0]) }); child.on('exit', () => j(Error('Chrome ended: ' + b.slice(-400)))) });
  const tabs = await (await fetch(`http://127.0.0.1:${new URL(ws).port}/json`)).json();
  const s = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl); await new Promise(r => s.onopen = r);
  let id = 0; const wait = new Map(), events = [];
  // A page that broke down answers nothing any more, and one that is stuck neither. Nobody waits for them for ever.
  const lost = why => { for (const [i, f] of wait) { wait.delete(i); f({ error: why }) } };
  s.onclose = () => lost('Chrome is gone');
  s.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { const f = wait.get(d.id); wait.delete(d.id); if (f) f(d) } else if (d.method === 'Inspector.targetCrashed') lost('the page broke down'); else events.push(d) };
  const call = (method, params = {}) => new Promise((r, j) => { const i = ++id, t = setTimeout(() => { wait.delete(i); j(Error(method + ': no answer for two minutes ' + String(params.expression || '').slice(0, 120))) }, 120000); wait.set(i, d => { clearTimeout(t); d.error ? j(Error(method + ' ' + JSON.stringify(d.error) + ' ' + String(params.expression || '').slice(0, 120))) : r(d.result) }); s.send(JSON.stringify({ id: i, method, params })) });
  for (const x of ['Inspector', 'Page', 'Runtime', 'Log', 'Network']) await call(x + '.enable');
  await call('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = async e => { const r = await call('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails).slice(0, 600)); return r.result.value };
  const until = async (e, most = 15000) => { for (const t = Date.now(); Date.now() - t < most; await sleep(50)) { try { if (await js(e)) return true } catch {} } return false };
  const open = async (url, o = {}) => {
    const w = o.w || 1440, h = o.h || 900;
    await call('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: o.scale || 1, mobile: w < 700 });
    await call('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: o.dark ? 'dark' : 'light' }] });
    await call('Page.navigate', { url: 'about:blank' }); await sleep(30); events.length = 0; await call('Page.navigate', { url });
    return until(o.until || "document.readyState==='complete'", o.most);
  };
  const picture = async (file, full) => { const p = { format: 'png', captureBeyondViewport: !!full }; if (full) { const m = (await call('Page.getLayoutMetrics')).cssContentSize; p.clip = { x: 0, y: 0, width: m.width, height: Math.min(m.height, 6000), scale: 1 } } fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, Buffer.from((await call('Page.captureScreenshot', p)).data, 'base64')) };
  // What went wrong since the last `open`: errors in the page, files that did not come.
  const faults = () => events.flatMap(e => e.method === 'Runtime.exceptionThrown' ? [e.params.exceptionDetails.exception?.description || e.params.exceptionDetails.text] : e.method === 'Log.entryAdded' && e.params.entry.level === 'error' ? [e.params.entry.text + ' ' + (e.params.entry.url || '')] : []);
  const asked = () => events.filter(e => e.method === 'Network.requestWillBeSent').map(e => e.params.request.url);
  const bytes = () => events.filter(e => e.method === 'Network.loadingFinished').reduce((n, e) => n + e.params.encodedDataLength, 0);
  const close = async () => { s.close(); await ended(child); process.off('exit', end); away(profile) };
  return { call, js, until, open, picture, faults, asked, bytes, close };
}
