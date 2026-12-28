// node proof/person.mjs PAGE.html OUT_FOLDER [SMALL_PAGES] [chrome | safari | PATH_OF_A_CHROME] : uses the page like a person, with real
// keys and real clicks, and takes pictures. SMALL_PAGES: the folder that proof/small_pages.sh made; each page in it is opened, too ('' for none).
// The page of python-stdnum is expected. It ends with 1 when something is not as it should be.
import fs from 'node:fs'; import path from 'node:path'; import { pathToFileURL } from 'node:url'; import { browser, sleep } from './browser.mjs';
const [, , file, out, small = '', kind = 'chrome'] = process.argv, url = pathToFileURL(path.resolve(file)).href;
setTimeout(() => { console.log('too long'); process.exit(1) }, 220000).unref();
const b = await browser(kind, out), { js, key, type, click, button } = b; let bad = 0, looks = 0, W = 1440, page = url;
const ok = (what, yes, seen) => { looks++; console.log((yes ? 'ok    ' : 'WRONG ') + what + (yes ? '' : ': ' + JSON.stringify(seen))); if (!yes) bad++ };
const open = async (q, o = {}) => { W = o.w || 1440; await b.go(page + q, o) };
const story = () => js("document.getElementById('story').textContent"), hash = () => js('decodeURIComponent(location.hash)');
const shot = async (n, full) => { const wide = await js('document.documentElement.scrollWidth'); ok(n + ' fits the width', wide <= W + 1, wide); await b.shot(path.join(out, n + '.png'), full) };

const save = async n => { const f = path.join(out, 'Boston.png'); fs.rmSync(f, { force: true }); await click("document.getElementById('save')"); await sleep(900); ok('the picture is saved: ' + n, fs.existsSync(f), fs.readdirSync(out)); if (fs.existsSync(f)) fs.renameSync(f, path.join(out, 'boston-' + n + '.png')) };
await open('?lang=en');
ok('starts with Boston', /Boston was here for 15 years and 9 months, at most 526 times/.test(await story()), await story());
ok('says that it still stands in a file that is not counted', /still stands 3 times in files that are not counted, for example in stdnum\/oui.dat/.test(await js("document.querySelector('.side').textContent")), await story());
await shot('01-start');
// Without a mouse (as on the computers of GitHub) the page leaves the focus alone, so the word is clicked first.
if (!await js("matchMedia('(pointer:fine)').matches")) { await click("document.querySelector('input[type=text]')"); await sleep(200) }
await type('http'); ok('typing takes the place of the old word', /^http has been here since the first change/.test(await story()), await story()); await shot('02-typed');
// A link right after typing. On a slow computer the page writes the typed word into the address before the news about the link has come. Here
// the news is held back on purpose: the address changes without a word, and the page hears of it half a second later.
await js("(() => { const f = document.querySelector('input[type=text]'); f.value = 'Boston'; f.dispatchEvent(new Event('input', { bubbles: true })); history.replaceState(null, '', '#w=isdigit') })()"); await sleep(500);
ok('the page writes nothing over a link that was just used', await hash() === '#w=isdigit', await hash()); await js("dispatchEvent(new HashChangeEvent('hashchange')),1"); await sleep(400); ok('and follows it', /^isdigit has been here/.test(await story()), await story());
await open('?lang=en'); if (!await js("matchMedia('(pointer:fine)').matches")) { await click("document.querySelector('input[type=text]')"); await sleep(200) } await type('http');
ok('the word stands in the address', (await hash()) === '#w=http', await hash());
await click(button('Put another word beside it')); await type('https'); ok('two words', /http is here 5\d times, https 1,\d\d\d times/.test(await story()), await story()); await shot('03-two-words');
await click("document.querySelectorAll('.field input')[1]"); await type('isdigi'); ok('half a word beside a whole one', /No whole word is written like that.*isdigit/.test(await story()), await story());
await click("document.querySelectorAll('.drop')[1]"); await click("document.querySelector('.field input')"); await type('donwl');
ok('half a word shows the whole one in a pale tone', /No whole word is written like that.*donwload/.test(await story()), await story()); await shot('04-half-a-word');
await key('Tab'); await sleep(300); ok('Tab takes it', /^donwload was here for 10 years/.test(await story()), await story()); await shot('05-taken');
await click("document.querySelector('.field input')"); await type('zebra'); ok('never is not said, because something was left out', /^zebra was not found in the files that this page counts/.test(await story()) && /Not looked at: files and folders that are not counted \(4\), side branches/.test(await js("document.querySelector('.side').textContent")), await js("document.querySelector('.side').textContent")); await shot('06-never');
await click("document.querySelector('.field input')"); await type('raise ValueError('); ok('more than a word: it does not say "never"', /single words only/.test(await story()) && !/never/.test(await story()), await story()); await shot('07-text');
await click("document.querySelector('.field input')"); await type('q7ZpL2mX9vRt4KsW8nYb'); ok('like a key: it does not say "never", and names the command', /cannot say.*grepback q7ZpL/.test(await story()), await story());
await click("document.querySelector('.field input')"); await key('Backspace'); await sleep(300); ok('empty field', /^Type a word/.test(await story()), await story()); await shot('08-empty');
await click("document.querySelectorAll('.gallery a')[1]"); ok('a small picture opens the pair with its numbers', /^In the newest change isdigit is here 8 times, isdigits 379 times\.$/.test(await story()), await story()); await sleep(250); await shot('09-pair');
await open('?lang=en');
{ await b.move(460, 700); await sleep(150); ok('the pointer cuts the layers', await js("document.querySelector('.ground').classList.contains('cutting')"), 0); await shot('10-cut');
  await click([460, 700]); await click(button('Newer change')); ok('newer change', await js("/Boston|times/.test(document.querySelector('.cut .say').textContent)"), 0); await shot('11-newer') }
await b.move(5, 5);
await js("document.querySelector('.catch').focus()"); for (const k of ['ArrowUp', 'ArrowDown', 'ArrowDown']) await key(k); { const v = await js("document.querySelector('.catch').getAttribute('aria-valuetext')"); ok('arrow keys go from change to change', /2026: 526 times/.test(v), v) }
await click("document.querySelector('summary')"); ok('the list of changes', await js("document.querySelectorAll('#table tbody tr').length") === 279, 0); ok('a link has enough digits', await js("/\\/commit\\/5d4ad17[0-9a-f]{3}$/.test(document.querySelector('#table tbody a').href)"), 0);
await save('en');
ok('no link into the own disk is offered', await js("document.getElementById('copy').hidden&&document.getElementById('hash').hidden"), 0);
await shot('12-whole-page', true);
await click("[...document.querySelectorAll('#gone button')].find(b=>b.textContent==='Fifth')"); ok('a word of the list', /^Fifth was here/.test(await story()), await story());
await open('?lang=en#w=Cleanup'); await click("[...document.querySelectorAll('#last .chips button')][0]"); ok('what came in the same change', /^Cleanup has been gone since .* cleanup is here/.test(await story()), await story()); await shot('13-same-change');
await click("document.getElementById('lang')"); await sleep(900); ok('Arabic, with the same words', await js("document.documentElement.dir==='rtl'") && /w=Cleanup&w=cleanup/.test(await hash()), await hash()); await shot('14-arabic');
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
  await at('left', '#w=sunshine4867'); ok('a password: not "never"', !/never/.test(await story()) && /words that stood as a password/.test(await side()), await side());
  await at('one', '#w=python4'); ok('a word with a digit is no password by itself', /^python4 was never here/.test(await story()), await story());
  await at('left', '#w=caf%C3%A9'); ok('the same letters in other signs', /written with other signs/.test(await story()), await story());
  await at('branch', '#w=bar'); ok('on a branch: not "never"', !/never/.test(await story()) && /side branches/.test(await side()), await side());
  await at('open', '#w=waiting'); ok('on a branch that is not merged: not "never"', !/never/.test(await story()) && /branches that are not merged/.test(await side()), await side());
  await at('beside', ''); { const o = await js("[...document.querySelectorAll('#since-sel option')].map(x=>x.textContent)"); ok('one version for each branch, finished ones only, and an honest date', JSON.stringify(o) === '["2.0  (its branch began in June 2024)","1.0  (January 2024)"]', o);
    await js("(()=>{const s=document.querySelector('#since-sel');s.selectedIndex=0;s.dispatchEvent(new Event('change'))})()"); const w = await js("document.getElementById('new').innerText"); ok('new since the branch began', /laterName/.test(w) && !/early/.test(w), w) }
  await at('names', '#w=comesAndGoes'); ok('it came back nine times', /left and came back 9 times/.test(await story()), await story()); await shot('names-back');
  const long = 'aVeryLongNameThatSomebodyReallyWrote'.repeat(2) + 'AndItGoesOnUntilOneHundred'; await at('names', '#w=' + long); ok('the longest name', /^aVeryLongNameThatSom….* was here one time only, for 4 years/.test(await story()), await story()); await shot('names-long');
  await at('names', '#w=pairOne&w=pairTwo'); ok('two that go together', /go together/.test(await story()), await story()); await shot('names-pair');
  for (const [w, n] of [[1440, 'wide'], [390, 'phone']]) for (const [q, m] of [['#w=فاتورة', 'one'], ['#w=فاتورة&w=pairOne', 'two'], ['#w=فاتورة&w=comesAndGoes&w=pairTwo', 'three'], ['#w=' + long, 'long']]) { await open('?lang=ar' + q, { w, h: 844, dark: m === 'two' }); await shot(`names-ar-${m}-${n}`) }
  page = base;
}
for (const e of await b.seen()) ok('no error, and nothing is fetched', false, e);
await b.close(); console.log(`${b.name}: ${looks} looks, ${bad ? bad + ' wrong' : 'all right'}`); process.exit(bad ? 1 : 0);
