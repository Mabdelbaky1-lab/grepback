// node site/read.mjs SITE OUT : everything that a person can read on a finished site, as plain text files, so that a page can be read from top to
// bottom without opening it: above all for names of people, before "looked_at" is written into site/projects.json. For each project and language one file:
// the whole page, each word that the page brings up with its sentences and notes, each story with its words, what came and what went since each
// version, and the titles and texts that a link shows. No library, no network: the site is shown on this computer only, in Chrome.
import fs from 'node:fs'; import path from 'node:path'; import { chrome } from './chrome.mjs'; import { serve } from './serve.mjs';
const [, , folder, out] = process.argv, info = JSON.parse(fs.readFileSync(path.join(folder, 'site.json'), 'utf8')), s = await serve(folder), c = await chrome();
fs.mkdirSync(out, { recursive: true }); const write = (name, lines) => { fs.writeFileSync(path.join(out, name), lines.join('\n') + '\n'); console.log(`${name}: ${lines.length} lines`) };
const ready = "document.documentElement.dataset.ready==='2'", text = e => `(${e}).innerText.split('\\n').map(x=>x.trim()).filter(Boolean).join('\\n')`, html = x => x.replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
let bad = 0;
try {
  for (const lang of ['', 'ar/']) { await c.open(s.address + lang); write(`first-page-${lang ? 'ar' : 'en'}.txt`, [await c.js(text('document.body'))]) }
  for (const p of info.projects) for (const lang of ['', 'ar/']) {
    const o = []; if (!await c.open(`${s.address}${p.name}/${lang}`, { until: ready, most: 60000 })) { bad++; console.log('WRONG  the page did not open: ' + p.name); continue }
    await c.js("(async()=>{for(const x of document.querySelectorAll('#look li')){x.scrollIntoView({block:'center'});for(let k=0;k<200&&!x.querySelector('path');k++)await new Promise(r=>setTimeout(r,50))}scrollTo(0,0)})()");
    o.push('######## THE WHOLE PAGE', await c.js(text('document.body')), '', '######## THE STORIES', ...await c.js("[...document.querySelectorAll('#look li')].map(li=>[...li.querySelectorAll('.names bdi')].map(b=>b.textContent).join(' ')+'  |  '+li.querySelector('.say').textContent)"), '', '######## EACH WORD THAT THE PAGE BRINGS UP: its sentence, its notes, its list');
    for (const ws of p.all) {
      await c.js(`location.hash=${JSON.stringify('#' + ws.map(w => 'w=' + encodeURIComponent(w)).join('&') + (ws.length === 2 ? '&gone=' : ''))}`);
      if (!await c.until(`${JSON.stringify(ws)}.every(w=>[...document.querySelectorAll('.field input')].some(i=>i.value===w))&&!document.querySelector('.field.wait')&&document.getElementById('story').textContent.length>9`, 20000)) { bad++; console.log(`WRONG  ${p.name}: ${ws.join(' ')} was not drawn`); continue }
      await new Promise(r => setTimeout(r, 350)); // the part below the picture follows a moment later
      o.push('== ' + ws.join(' '), ...await c.js(`[...document.querySelectorAll('.side p')].map(e=>'   '+e.textContent).concat([...document.querySelectorAll('.ground .note')].map(e=>'   . '+e.innerText.replace(/\\s+/g,' ')),[...document.querySelectorAll('#last p')].map(e=>'   > '+e.textContent),[...document.querySelectorAll('.also button')].length?['   also: '+[...document.querySelectorAll('.also button')].map(e=>e.textContent).join(', ')]:[])`));
    }
    o.push('', '######## WHAT CAME AND WHAT WENT, SINCE EACH VERSION', ...(await c.js("(()=>{const s=document.getElementById('since-sel'),o=[],l=id=>[...document.querySelectorAll('#'+id+' li')].map(x=>x.innerText.replace(/\\s+/g,' ').trim()).join(', ');for(const x of s.options){s.value=x.value;s.dispatchEvent(new Event('change'));o.push('== '+x.textContent,'   + '+l('new'),'   - '+l('gone'))}return o})()")));
    o.push('', '######## WHAT A LINK SHOWS'); for (const ws of fs.readdirSync(path.join(folder, p.name, lang, 'w'))) { const t = fs.readFileSync(path.join(folder, p.name, lang, 'w', ws, 'index.html'), 'utf8'), m = k => html(new RegExp(`property="og:${k}" content="([^"]*)"`).exec(t)?.[1] || ''); o.push(`${ws}  |  ${m('title')}  |  ${m('description')}`) }
    if (c.faults().length) { bad++; console.log('WRONG  errors in the page: ' + c.faults().join(' ')) } write(`${p.name}-${lang ? 'ar' : 'en'}.txt`, o);
  }
} finally { await c.close(); s.close() }
process.exit(bad ? 1 : 0);
