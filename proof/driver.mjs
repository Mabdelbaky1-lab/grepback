// node proof/driver.mjs PORT : a very small WebDriver for the Chrome on this computer. The real drivers (geckodriver, safaridriver) are not
// everywhere; this one is enough to try proof/webdriver.mjs before it runs on another computer. https://www.w3.org/TR/webdriver2/
import http from 'node:http'; import { chrome, sleep } from '../site/chrome.mjs';
const NAME = 'element-6066-11e4-a52e-4f735466cecf', KEYS = { '\uE004': ['Tab', 9], '\uE003': ['Backspace', 8], '\uE013': ['ArrowUp', 38], '\uE015': ['ArrowDown', 40] };
let c = null; const size = { w: 1440, h: 900 };
const find = id => `window.__found[${+id}]`;
const click = async id => { const [x, y] = await c.js(`(()=>{const e=${find(id)};e.scrollIntoView({block:'nearest'});const r=e.getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]})()`); for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await c.call('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: type === 'mouseMoved' ? 0 : 1 }) };
const todo = {
  'POST session': async () => { c = await chrome(); return { sessionId: 'one', capabilities: { browserName: 'chrome' } } },
  'DELETE session/one': async () => { await c.close(); c = null; return null },
  'POST session/one/url': async b => { await c.open(b.url, size); return null },
  'POST session/one/window/rect': async b => { size.w = b.width; size.h = b.height; await c.call('Emulation.setDeviceMetricsOverride', { width: b.width, height: b.height, deviceScaleFactor: 1, mobile: false }); return b },
  'POST session/one/execute/sync': b => c.js(`(function(){${b.script}}).apply(null,${JSON.stringify(b.args)})`),
  'POST session/one/element': async b => { const n = await c.js(`(()=>{const e=document.querySelector(${JSON.stringify(b.value)});return e?(window.__found=window.__found||[]).push(e)-1:-1})()`); if (n < 0) throw Error('no such element'); return { [NAME]: String(n) } },
  'GET session/one/screenshot': async () => (await c.call('Page.captureScreenshot', { format: 'png' })).data,
};
const server = http.createServer(async (q, r) => {
  let text = ''; for await (const d of q) text += d;
  const what = q.method + ' ' + q.url.slice(1), part = /^POST session\/one\/element\/(\d+)\/(click|value|clear)$/.exec(what);
  const say = (code, value) => { r.writeHead(code, { 'content-type': 'application/json' }); r.end(JSON.stringify({ value })) };
  try {
    const body = text ? JSON.parse(text) : {};
    if (what === 'GET status') return say(200, { ready: true });
    if (part?.[2] === 'click') { await click(part[1]); return say(200, null) }
    if (part?.[2] === 'clear') { await c.js(`(e=>{e.focus();e.value='';e.blur()})(${find(part[1])})`); return say(200, null) }
    if (part) { await c.js(`document.activeElement===${find(part[1])}||(${find(part[1])}.focus(),1)`); for (const x of body.text) { const k = KEYS[x]; if (k) { await c.call('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k[0], code: k[0], windowsVirtualKeyCode: k[1] }); await c.call('Input.dispatchKeyEvent', { type: 'keyUp', key: k[0], code: k[0], windowsVirtualKeyCode: k[1] }) } else { await c.call('Input.dispatchKeyEvent', { type: 'keyDown', text: x, key: x, unmodifiedText: x }); await c.call('Input.dispatchKeyEvent', { type: 'keyUp', key: x }) } await sleep(10) } return say(200, null) }
    if (!todo[what]) return say(404, { error: 'unknown command', message: what, stacktrace: '' });
    say(200, (await todo[what](body)) ?? null);
  } catch (e) { say(500, { error: 'unknown error', message: String(e.message), stacktrace: '' }) }
});
server.listen(+process.argv[2], '127.0.0.1');
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await c?.close(); process.exit(0) });
