// node site/pictures.mjs : draws the pictures that never change, from web/sign.svg and the letters of the page: the icon for a phone
// (icon-180.png), the picture that a link to the first page shows (link-en.png, link-ar.png), and the one for the project on GitHub
// (github.png, 1280 x 640: Settings, Social preview). Run it again when the sign, the texts or the letters change.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
import { chrome } from './chrome.mjs'; import { serve } from './serve.mjs';
const here = path.dirname(fileURLToPath(import.meta.url)), at = (...p) => path.join(here, ...p), sign = fs.readFileSync(at('../web/sign.svg'), 'utf8');
const font = n => `url(data:font/woff2;base64,${fs.readFileSync(at('../web/fonts', `alyamama-${n}.woff2`)).toString('base64')})`;
const letters = `@font-face{font-family:A;src:${font('latin')};font-weight:300 900}@font-face{font-family:A;src:${font('arabic')};font-weight:300 900;unicode-range:U+0600-06FF}*{margin:0;box-sizing:border-box}`;
// The life of a word that was cut off: thin at the bottom, wide at the top, and the newest layers above it are empty.
const shape = (w, h) => { const half = y => w * .5 * (1 - y / h) ** .72 + 3, p = []; for (let k = 0; k <= 60; k++) p.push([w / 2 + half(h * k / 60), h * k / 60]); return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><path fill="#2b1c47" d="M${[...p, ...[...p].reverse().map(([x, y]) => [w - x, y])].map(q => q.map(n => n.toFixed(1)).join(' ')).join('L')}Z"/></svg>` };
const link = (w, h, lang, a, b, c) => `<!DOCTYPE html><html lang="${lang}" dir="${lang === 'ar' ? 'rtl' : 'ltr'}"><meta charset="utf-8"><style>${letters}
body{width:${w}px;height:${h}px;overflow:hidden;background:#fff;color:#231a33;font-family:A;position:relative}
.ground{position:absolute;inset:210px 0 0;display:grid;grid-template-rows:repeat(6,1fr)}${[0, 1, 2, 3, 4, 5].map(k => `.ground i:nth-child(${k + 1}){background:color-mix(in srgb,#dca64e ${Math.round((k / 5) ** .9 * 100)}%,#f7e9b9)}`).join('')}
h1{position:absolute;top:${lang === 'ar' ? 44 : 58}px;inset-inline:56px;font:800 ${lang === 'ar' ? 84 : 96}px/1.35 A;letter-spacing:${lang === 'ar' ? 0 : '-.015em'};white-space:nowrap}
svg.life,.life{position:absolute;inset-inline-end:90px;top:${210 + Math.round((h - 210) / 6)}px}
.say{position:absolute;inset-inline-start:56px;bottom:52px;color:#33244c;font:400 34px/1.45 A;max-width:620px}.say b{display:flex;gap:18px;align-items:center;font:800 52px/1.3 A;margin-bottom:10px}.say b svg{width:60px;height:60px}</style>
<div class="ground">${'<i></i>'.repeat(6)}</div><h1>${a}</h1><div class="life">${shape(400, Math.round((h - 210) * 5 / 6))}</div><div class="say"><b>${sign}Grepback</b>${b}</div></html>`;
const texts = Object.fromEntries(fs.readFileSync(at('texts.csv'), 'utf8').split('\n').filter(l => l.startsWith('home.h1,')).map(l => [0, l.split(',')])), [, en, ar] = texts[0];
const lead = { en: 'When a word came into your code, how often it was used, and when it left.', ar: 'متى ظهرت الكلمة في شيفرتك، وكم مرة وردت، ومتى اختفت.' };
const list = [['icon-180.png', 180, 180, `<!DOCTYPE html><style>*{margin:0}svg{display:block;width:180px;height:180px}</style>${sign}`], ['link-en.png', 1200, 630, link(1200, 630, 'en', en, lead.en)], ['link-ar.png', 1200, 630, link(1200, 630, 'ar', ar, lead.ar)], ['github.png', 1280, 640, link(1280, 640, 'en', en, lead.en)]];
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'grepback-pictures-')), s = await serve(folder), c = await chrome();
for (const [name, w, h, text] of list) { fs.writeFileSync(path.join(folder, 'index.html'), text); await c.open(s.address, { w, h }); await c.js('document.fonts.ready.then(()=>1)'); await c.picture(at('look', name)); console.log(name, w + ' x ' + h, fs.statSync(at('look', name)).size + ' bytes') }
await c.close(); s.close(); fs.unlinkSync(path.join(folder, 'index.html')); fs.rmdirSync(folder);
