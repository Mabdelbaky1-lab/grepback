// node site/serve.mjs FOLDER [PORT] : shows a finished site on this computer only, as GitHub would: http://127.0.0.1:PORT/
// The pages load their parts, and a browser allows that only from an address, not from the disk.
import fs from 'node:fs'; import http from 'node:http'; import path from 'node:path'; import zlib from 'node:zlib'; import { fileURLToPath } from 'node:url';
const KIND = { html: 'text/html; charset=utf-8', json: 'application/json', js: 'text/javascript', css: 'text/css', svg: 'image/svg+xml', png: 'image/png', woff2: 'font/woff2', txt: 'text/plain; charset=utf-8', xml: 'application/xml', bin: 'application/octet-stream' };
// `under`: the way below which the site lies on GitHub, for example /grepback/. Only below it GitHub shows the 404.html of the site.
export async function serve(folder, port = 0, under = '/') {
  const root = fs.realpathSync(folder), asked = [];
  const server = http.createServer((q, r) => {
    let f; try { f = path.join(root, decodeURIComponent(new URL(q.url, 'http://x').pathname)) } catch { r.writeHead(400).end(); return }
    const say = (code, file, more = {}) => { asked.push([code, q.url, q.method]); // GitHub squeezes texts on the way, so that the bytes that arrive here are about those that arrive there.
      const end = path.extname(file).slice(1), small = ['html', 'json', 'js', 'css', 'svg', 'xml', 'txt'].includes(end) && /gzip/.test(q.headers['accept-encoding'] || ''), data = fs.readFileSync(file);
      r.writeHead(code, { 'content-type': KIND[end] || 'application/octet-stream', ...(small ? { 'content-encoding': 'gzip' } : {}), ...more }); r.end(q.method === 'HEAD' ? undefined : small ? zlib.gzipSync(data, { level: 6 }) : data) };
    const here = p => p === root || p.startsWith(root + path.sep), at = p => { try { return fs.statSync(p) } catch { return null } };
    if (here(f) && at(f)?.isDirectory()) { if (!q.url.split('?')[0].endsWith('/')) { asked.push([301, q.url, q.method]); r.writeHead(301, { location: q.url.split('?')[0] + '/' }).end(); return } f = path.join(f, 'index.html') }
    if (here(f) && at(f)?.isFile()) return say(200, f);
    const none = path.join(root, under, '404.html'); if (at(none)) return say(404, none); asked.push([404, q.url, q.method]); r.writeHead(404).end('not here');
  });
  await new Promise(r => server.listen(port, '127.0.0.1', r));
  return { address: `http://127.0.0.1:${server.address().port}/`, asked, close: () => { server.closeAllConnections(); server.close() } };
}
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) { const s = await serve(process.argv[2], +(process.argv[3] || 8321)); console.log('Open ' + s.address + ' and end it with Ctrl+C') }
