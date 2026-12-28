/* The page of one project. No library, and no server that answers: the words come from `openBook`, which is one.js in a page that is
   one file, and parts.js in a page for the web. There a word may still be on its way; the page says so and draws it when it comes. */
(async function(){'use strict';
/* the words behind the # as they are now; the address itself comes a moment after the last key */
let here=()=>location.hash;
const D=document,H=D.documentElement,box=id=>D.getElementById(id);
/* the language: a page for the web has an address for each; one file goes by its address, else by the browser */
const WEB=H.dataset.web!==undefined,lang=WEB?H.lang:(x=>TEXTS[x]?x:(navigator.language||'').toLowerCase().startsWith('ar')?'ar':'en')(new URLSearchParams(location.search).get('lang')),rtl=lang==='ar',T=TEXTS[lang];
H.lang=lang;H.dir=rtl?'rtl':'ltr';D.querySelectorAll('[data-t]').forEach(e=>e.textContent=T[e.dataset.t]);
{const a=box('lang'),o=rtl?'en':'ar',to=WEB?(rtl?'../':'ar/'):'?lang='+o;a.textContent=T.lang;a.lang=a.hreflang=o;a.href=to;a.addEventListener('click',()=>{a.href=to+here()})}
const loc=lang==='ar'?'ar-SA-u-ca-gregory-nu-latn':'en-GB';
const nf=new Intl.NumberFormat(loc),pr=new Intl.PluralRules(lang);
const el=(t,a,...c)=>{const e=D.createElement(t);for(const k in a||{}){if(k==='on')for(const v in a.on)e.addEventListener(v,a.on[v]);else if(k==='cls')e.className=a[k];else if(a[k]!==null&&a[k]!==undefined&&a[k]!==false)e.setAttribute(k,a[k]===true?'':a[k])}e.append(...c.flat().filter(x=>x!==null&&x!==undefined));return e};
const short=w=>w.length>34?w.slice(0,20)+'…'+w.slice(-10):w;
const w_=w=>el('bdi',{cls:'w',title:w.length>34?w:null},short(w));
/* t('key',{a:node or text}) gives a list of texts and nodes, so a word never becomes HTML */
const t=(k,o)=>{if(T[k]===undefined)throw Error('text '+k);return fill(T[k],o)};
const fill=(s,o)=>{return s.split(/(\{\w+\})/).filter(Boolean).map(p=>{const m=/^\{(\w+)\}$/.exec(p);return m?(o&&o[m[1]]!==undefined?o[m[1]]:p):p})};
const ts=(k,o)=>t(k,o).map(x=>x.textContent!==undefined?x.textContent:x).join('');
const n_=(b,n)=>{const k=b+'.'+pr.select(n);return ts(T[k]?k:b+'.other',{n:nf.format(n)})};
const uses=n=>n_('uses',n);
/* whatever goes wrong: a sentence, never an empty page */
const sorry=k=>{const s=box('stage');s.textContent='';s.append(el('p',{cls:'notice',role:'alert'},T[k],k==='e.disk'?[' ',el('bdi',{cls:'code'},'grepback --page FILE.html')]:null));D.body.classList.add('failed')};
const trouble=e=>T['e.'+e.message]?'e.'+e.message:'e.failed';
addEventListener('error',e=>{if(!H.dataset.ready)sorry('e.broken')});addEventListener('unhandledrejection',()=>{if(!H.dataset.ready)sorry('e.broken')});
const asked=()=>new URLSearchParams(location.hash.slice(1)).getAll('w').filter(Boolean).slice(0,3);
/* the empty picture has the height of the one that comes, so nothing jumps */
if(asked().length)box('stage').className='stage n'+asked().length;
let B;try{try{new DecompressionStream('deflate-raw')}catch(e){throw Error('old')}B=await openBook(asked())}catch(e){sorry(trouble(e));return}
const P=B.head,C=B.changes,N=C.length,shallow=!P.history_complete;
/* time: the main line, made to run forward only (a clock of one author may be wrong) */
const X=[];C.forEach((c,i)=>X.push(i?Math.max(c[1],X[i-1]):c[1]));
/* the picture is one hour high at least: a project can have one change only, or two in the same second */
const T0=X[0],TL=X[N-1],T1=Math.max(TL,T0+3600),SPAN=T1-T0;
/* the page counts from today, because it may be opened long after it was made */
const TODAY=Math.max(TL,Date.now()/1000);
const day=i=>fmtDay(X[i]);
/* Safari writes an Arabic day as "3 مايو، 2026"; inside a sentence that comma is wrong */
const dates=o=>{const f=new Intl.DateTimeFormat(loc,{timeZone:'UTC',...o});return{format:d=>f.format(d).replace(/،(?= \d{4})/,'')}};
const df=dates({day:'numeric',month:'long',year:'numeric'}),mf=dates({month:'long',year:'numeric'}),tf=dates({day:'numeric',month:'long',year:'numeric',hour:'2-digit',minute:'2-digit',hourCycle:'h23'});
function fmtDay(s){return (SPAN<5*86400?tf:df).format(new Date(s*1000))}
function dur(a,b){const A=new Date(a*1000),B=new Date(b*1000);let m=(B.getUTCFullYear()-A.getUTCFullYear())*12+B.getUTCMonth()-A.getUTCMonth();if(B.getUTCDate()<A.getUTCDate())m--;
 if(m<1){const d=Math.floor((b-a)/86400);return d<1?T['d.zero']:n_('d',d)}
 const y=Math.floor(m/12);m%=12;return !y?n_('m',m):!m?n_('y',y):ts('and',{a:n_('y',y),b:n_('m',m)})}

/* ---- the list of words ---- */
const cache=new Map();
/* the life of a word; null: it is not in the list, undefined: its part is not here yet */
function life(w){if(cache.has(w))return cache.get(w);const x=B.word(w);if(x===undefined)return x;let r=null;if(x){r={w,s:[],top:0,topI:0,backs:0,files:x.files};for(const[a,b]of x.hits){if(r.s.length&&r.s[r.s.length-1][1]===0&&b)r.backs++;r.s.push([a,b]);if(b>r.top){r.top=b;r.topI=a}}
 r.first=r.s[0][0];r.last=r.s[r.s.length-1];r.now=r.last[1];r.gone=r.now===0}cache.set(w,r);return r}
const countAt=(L,i)=>{let a=0,b=L.s.length;while(a<b){const m=(a+b)>>1;L.s[m][0]<=i?a=m+1:b=m}return a?L.s[a-1][1]:0};
/* words that stand only in data and tests, parts of names of people, numbers: answered when typed, never proposed */
const quiet=w=>life(w).files===0;
/* typed: what somebody typed as a whole. Its other spellings are shown in any case, but not those of its beginning, which can be a name */
function begins(x,max,typed=true){const k=x.toLowerCase();return B.near(x).filter(w=>!quiet(w)||typed&&w.toLowerCase()===k).map(w=>[w,life(w).top]).sort((p,r)=>(r[0].startsWith(x)-p[0].startsWith(x))*1e9+r[1]-p[1]).slice(0,max).map(x=>x[0])}

/* ---- colours from the style sheet ---- */
const css=n=>getComputedStyle(H).getPropertyValue('--'+n).trim();
const hex=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16));
const mix=(a,b,k)=>{const x=hex(a),y=hex(b);return '#'+x.map((v,i)=>Math.round(v+(y[i]-v)*k).toString(16).padStart(2,'0')).join('')};
/* ---- layers: a year, a month, a day or an hour each ---- */
function layers(a,b){const span=b-a,u=span>3*365*86400?'y':span>75*86400?'m':span>3*86400?'d':'h',o=[];let d=new Date(a*1000);
 if(u==='y')d=new Date(Date.UTC(d.getUTCFullYear(),0,1));else if(u==='m')d=new Date(Date.UTC(d.getUTCFullYear(),d.getUTCMonth(),1));else if(u==='d')d=new Date(Date.UTC(d.getUTCFullYear(),d.getUTCMonth(),d.getUTCDate()));else d=new Date(Date.UTC(d.getUTCFullYear(),d.getUTCMonth(),d.getUTCDate(),Math.floor(d.getUTCHours()/(span>86400?6:1))*(span>86400?6:1)));
 const F=new Intl.DateTimeFormat(loc,{timeZone:'UTC',...(u==='m'?{month:'short',year:'numeric'}:u==='d'?{day:'numeric',month:'short'}:{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit',hourCycle:'h23'})});
 while(d.getTime()/1000<b){const s=d.getTime()/1000,e=new Date(d);u==='y'?e.setUTCFullYear(e.getUTCFullYear()+1):u==='m'?e.setUTCMonth(e.getUTCMonth()+1):u==='d'?e.setUTCDate(e.getUTCDate()+1):e.setUTCHours(e.getUTCHours()+(span>86400?6:1));o.push({a:s,b:e.getTime()/1000,name:u==='y'?String(d.getUTCFullYear()):F.format(d),n:d.getUTCFullYear(),u});d=e}
 return o}
/* the shape: a stepped outline, the same to both sides. y0 is the newest change. */
function outline(L,cx,unit,y,yNow,minH){const parts=[];let run=null;
 for(let k=0;k<L.s.length;k++){const[i,c]=L.s[k],bot=y(X[i]);let top=k+1<L.s.length?y(X[L.s[k+1][0]]):yNow;if(c&&bot-top<minH&&(k+1===L.s.length||L.s[k+1][1]===0))top=bot-minH;
  if(c){if(!run)parts.push(run=[]);run.push([Math.max(c*unit/2,.75),bot,top])}else run=null}
 return parts.map(r=>{let a='',b='';r.forEach(([h,bot,top],k)=>{a+=(k?'L':'M')+(cx+h).toFixed(2)+' '+bot.toFixed(2)+'L'+(cx+h).toFixed(2)+' '+top.toFixed(2);b='L'+(cx-h).toFixed(2)+' '+top.toFixed(2)+'L'+(cx-h).toFixed(2)+' '+bot.toFixed(2)+b});return a+b+'Z'}).join('')}
function gaps(L,y){const o=[];for(let k=0;k<L.s.length-1;k++)if(!L.s[k][1])o.push([y(X[L.s[k][0]]),y(X[L.s[k+1][0]])]);return o}
const S='http://www.w3.org/2000/svg',sv=(n,a)=>{const e=D.createElementNS(S,n);for(const k in a)e.setAttribute(k,a[k]);return e};
const COL=['--a','--b','--c'];

/* ---- state ---- */
const F=[];           /* the words in the fields */
let ask=false,cutI=null,cutW=null;
function fromHash(){const p=new URLSearchParams(location.hash.slice(1)),w=asked();F.length=0;(w.length?w:P.start.length?P.start:['TODO']).forEach(x=>F.push(x));ask=p.has('gone')&&F.length>1}
function hash(){const p=new URLSearchParams();F.filter(Boolean).forEach(w=>p.append('w',w));if(ask)p.append('gone','');return '#'+p.toString()}
here=()=>F.some(Boolean)?hash():location.hash;
/* writes the words into the address. step: a word was chosen, not typed, so the button of the browser leads back to the one before */
/* known: the address as the page has read or written it. When another one stands there, somebody has just used a link or the way back, and
   the news about it is still on its way: then nothing is written over it. */
let known=location.hash;
function address(step){if(location.hash===known&&F.some(Boolean)&&known!==hash())try{history[step?'pushState':'replaceState'](null,'',hash());known=location.hash}catch(e){/* Safari allows only so many in ten seconds */}}
/* other words by a button: what was typed until now stays in the address behind it */
function choose(change){address();change();F.forEach(w=>bad.delete(w));ask=false;cutI=null;address(true);build();go(true)}

/* what a field shows: the word itself, or in a pale tone the most used word that begins like it. wait: something is still on its way,
   bad: it will not come (the name of a text). Then there is no sentence about the word, only about that. */
const bad=new Map();
function shown(x){if(!x)return{L:null,part:false};const L=life(x),rest=B.ready(x)?{}:bad.has(x)?{bad:bad.get(x)}:{wait:true};if(L)return{L,part:false,...rest};if(L===undefined||rest.wait||rest.bad)return{L:null,part:false,...rest};
 const b=begins(x,1)[0];return b?{L:life(b),part:true}:{L:null,part:false}}
/* brings what the fields need. What comes quickly is drawn at once; after a moment of waiting the page says that it waits */
let slow=false,slowT=0,askT=0;
B.came=()=>{if(slow)draw(true)};
function bring(){clearTimeout(askT);const l=F.filter(x=>x&&!B.ready(x)&&!bad.has(x));if(!l.length)return;askT=setTimeout(()=>l.forEach(x=>B.need(x).catch(e=>bad.set(x,trouble(e))).then(()=>{if(F.includes(x)&&(slow||!F.some(y=>shown(y).wait)))go(true)})),60)}

/* ---- the picture on the page ---- */
const stage=D.getElementById('stage');
const surface=el('div',{cls:'surface'}),tries=el('div',{cls:'tries'}),fields=el('div',{cls:'fields'}),side=el('div',{cls:'side'}),ground=el('div',{cls:'ground'});
surface.append(tries,fields);
const svg=sv('svg',{'aria-hidden':'true',focusable:'false'}),bands=sv('g',{}),lifeG=sv('g',{}),leadG=sv('g',{class:'lead'});svg.append(bands,leadG,lifeG);
const over=el('div',{});const cut=el('div',{cls:'cut'}),say=el('div',{cls:'say','aria-live':'off'});cut.append(say);
const grab=el('div',{cls:'catch',tabindex:'0',role:'slider','aria-orientation':'vertical','aria-valuemin':'0','aria-valuemax':String(N-1)});
ground.append(svg,over,grab,cut);
let G=null,prev=null,anim=0,again=false,deep=0;
function geometry(){const W=ground.clientWidth,narrow=W<=760,n=F.length;
 const edge=parseFloat(getComputedStyle(H).fontSize)?Math.min(56,Math.max(16,W*.04)):16;
 const gut=edge+(LAY[0].u==='y'?(narrow?44:60):(narrow?86:112));
 const notes=n===1?(narrow?W*.6:W*.58):W-edge;
 const zone=(notes-gut-(n===1&&!narrow?24:0))/n;
 const c=F.map((_,i)=>gut+zone*(i+.5));
 return{W,H:ground.clientHeight,narrow,edge,gut,notes,zone,c,px:s=>rtl?W-s:s}}
const LAY=layers(T0,T1),drawable=()=>F.filter(w=>life(w)&&B.ready(w));
function draw(move){
 const V=F.map(shown);if(V.some(v=>v.wait)&&!slow){if(G&&G.c.length===F.length){placeFields(V,G);if(!slowT)slowT=setTimeout(()=>{slow=true;slowT=0;draw(move)},160);return}slow=true}
 if(!V.some(v=>v.wait)){slow=false;clearTimeout(slowT);slowT=0}const g=G=geometry();
 stage.style.setProperty('--notes',(F.length===1?g.notes:g.edge)+'px');
 const fut=ask&&V[0].L&&V[1]&&V[1].L&&!V[0].part&&!V[1].part?pace(V[0].L):null;const padB=34;let sky=0;if(fut){const per=(g.H-60)/SPAN;sky=Math.min(g.H*.32,Math.max(64,(fut[1]-T1)*per+34))}g.sky=sky;const padT=sky+26;g.y=s=>padT+(T1-s)/SPAN*(g.H-padT-padB);g.t=y=>T1-(y-padT)/(g.H-padT-padB)*SPAN;g.now=0;
 /* layers */
 bands.textContent='';leadG.textContent='';over.textContent='';if(sky)bands.append(sv('rect',{x:0,y:0,width:g.W,height:sky,style:'fill:var(--surface)'}));const top=css('top'),deep=css('deep'),A=[...LAY].reverse();
 A.forEach((b,i)=>{const y0=i?g.y(b.b):sky,y1=i===A.length-1?g.H:g.y(b.a);bands.append(sv('rect',{x:0,y:y0.toFixed(1),width:g.W,height:Math.max(0,y1-y0+.6).toFixed(1),fill:mix(top,deep,A.length<2?0:Math.pow(i/(A.length-1),.9))}));if(i)bands.append(sv('rect',{x:0,y:y0.toFixed(1),width:g.W,height:1,style:'fill:var(--on)','fill-opacity':.13}));
  const h=y1-y0,step=b.u==='y'?[1,2,5,10,20].find(s=>s*(g.H-60)/A.length>=20)||50:Math.ceil(20/((g.H-60)/A.length));
  if((b.u==='y'?b.n%step===0:i%step===0)&&y1-y0>0){const mid=Math.min(g.H-14,Math.max(14,(y0+y1)/2));over.append(el('span',{cls:'yr',style:'top:'+mid.toFixed(1)+'px'},b.name))}});
 /* shapes: one scale for all words on the page */
 const peak=Math.max(1,...V.map(v=>v.L?v.L.top:0)),unit=Math.min(g.narrow?10:14,(g.zone*(F.length>1?.78:.86))/peak);g.unit=unit;
 const paths=V.map((v,i)=>v.L?{d:outline(v.L,g.px(g.c[i]),unit,g.y,sky-(sky?0:2),3),v,i}:null);
 const put=()=>{lifeG.textContent='';paths.forEach(p=>{if(!p)return;const col='var('+COL[p.i]+')';gaps(p.v.L,g.y).forEach(([a,b])=>lifeG.append(sv('line',{x1:g.px(g.c[p.i]),x2:g.px(g.c[p.i]),y1:a,y2:b,stroke:col,'stroke-width':1.5,'stroke-dasharray':'1.5 6','stroke-linecap':'round'})));
   lifeG.append(sv('path',{d:p.d,style:'fill:'+col,'fill-opacity':p.v.part?.34:1}))})};
 if(fut){const L=V[0].L,x=g.px(g.c[0]),h=Math.max(1,L.now*unit/2),k=(g.H-60)/SPAN,ya=Math.max(6,sky-(fut[0]-T1)*k),yb=Math.max(6,sky-(fut[1]-T1)*k);
  bands.append(sv('path',{d:`M${x-h} ${sky}L${x} ${ya}L${x+h} ${sky}Z`,style:'fill:var(--a)','fill-opacity':.3}),sv('path',{d:`M${x-h} ${sky}L${x} ${yb}L${x+h} ${sky}`,fill:'none',style:'stroke:var(--a)','stroke-width':1.5,'stroke-dasharray':'5 5'}));
  over.append(el('div',{cls:'note soon',style:`inset-inline-start:${g.c[0]+h+14}px;top:${Math.max(4,yb-4)}px`},mf.format(new Date(fut[0]*1000)),' – ',mf.format(new Date(fut[1]*1000))))}
 cancelAnimationFrame(anim);
 const samp=V.map((v,i)=>sample(v.L,g,unit));
 if(move&&prev&&prev.length===samp.length&&!matchMedia('(prefers-reduced-motion:reduce)').matches){const from=prev,t0=performance.now();const fr=now=>{const k=Math.min(1,(now-t0)/170),e=1-Math.pow(1-k,3);if(k>=1){put();return}lifeG.textContent='';samp.forEach((s,i)=>{lifeG.append(sv('path',{d:blend(from[i],s,e,g.px(g.c[i]),g),style:'fill:var('+COL[i]+')','fill-opacity':V[i].part?.34:1}))});anim=requestAnimationFrame(fr)};fr(t0)}else put();
 prev=samp;
 notes(V,g);story(V);
 /* on a phone the sentence stands below the picture, where nobody sees that something is on its way or will not come */
 {const v=V.find(v=>v.wait)||V.find(v=>v.bad&&!v.L);if(g.narrow&&v)over.append(el('div',{cls:'note coming','aria-hidden':'true',style:`inset-inline-start:${g.gut}px;top:${g.sky+20}px;width:${g.W-g.gut-g.edge}px`},T[v.wait?'wait.part':v.bad]))}placeFields(V,g);ideas();showCut();box('save').disabled=!drawable().length;
 /* two words need more room above the ground than one: then the ground is made to fit the window again */
 if(depth()&&!again){again=true;draw(false);again=false;return}
 grab.setAttribute('aria-label',ts('plate',{w:F.filter(Boolean).join(', ')}));
}
const K=140;
function sample(L,g,unit){const o=new Float32Array(K);if(L)for(let k=0;k<K;k++){const s=g.t((k+.5)/K*g.H);if(s<T0||(k+.5)/K*g.H<g.sky)continue;let i=idx(s);o[k]=countAt(L,i)*unit/2}return o}
function blend(a,b,e,cx,g){const h=g.H/K;let l='',r='';for(let k=0;k<K;k++){const v=a[k]+(b[k]-a[k])*e;l+=(k?'L':'M')+(cx-v).toFixed(1)+' '+(k*h).toFixed(1)+'L'+(cx-v).toFixed(1)+' '+((k+1)*h).toFixed(1);r='L'+(cx+v).toFixed(1)+' '+((k+1)*h).toFixed(1)+'L'+(cx+v).toFixed(1)+' '+(k*h).toFixed(1)+r}return l+r+'Z'}
function idx(s){let a=0,b=N;while(a<b){const m=(a+b)>>1;X[m]<=s?a=m+1:b=m}return Math.max(0,a-1)}

/* ---- the notes beside the shape ---- */
const cameAs=L=>old(L)?'old':first(L)?'first':'came';
function events(L,max){const e=[],s=L.s;for(let k=0;k<s.length;k++){const was=k?s[k-1][1]:0,c=s[k][1];e.push({i:s[k][0],was,c,kind:!k?'came':!was?'again':!c?'left':c>was?'up':'down',size:Math.abs(c-was)})}
 const must=e.filter(x=>x===e[0]||(x.kind==='left'&&x===e[e.length-1]));const rest=e.filter(x=>!must.includes(x)&&(x.kind==='again'||x.kind==='left'||x.size>=Math.max(3,L.top*.12))).sort((a,b)=>(b.kind==='left'||b.kind==='again')-(a.kind==='left'||a.kind==='again')||b.size-a.size||b.i-a.i).slice(0,Math.max(0,max-must.length));
 return must.concat(rest).sort((a,b)=>b.i-a.i)}
/* the first line of the message; a public page holds none, and shows the change itself in its place */
const msg=(i,o)=>C[i][2]?el('div',{cls:'msg',dir:'auto',...o},C[i][2]):P.public?el('div',{cls:'msg'},link(i,true)):null;
/* seven digits to read; the address gets all ten that the page knows, because in a large project seven can mean two changes */
const link=(i,full)=>{const x=el('bdi',{},full?ts('r.change',{id:C[i][0]}):C[i][0]);return P.link?el('a',{href:P.link.replace('{commit}',C[i][4]),rel:'noreferrer'},x):x};
function notes(V,g){
 if(F.length===1){const v=V[0];if(!v.L)return;if(!v.L.gone)now(v.L,g.c[0],g,v.part);const ev=events(v.L,g.narrow?5:Math.max(5,Math.min(8,Math.floor(g.H/72))));const x=g.notes,wd=g.W-x-g.edge;
  const boxes=ev.map(e=>{const head=e.kind==='up'||e.kind==='down'?ts('n.'+e.kind,{x:nf.format(e.size)}):T['n.'+(e.kind==='came'?cameAs(v.L):e.kind)];
   const n=el('div',{cls:'note',style:`inset-inline-start:${x}px;width:${wd}px`},el('div',{},el('b',{},head),e.kind==='came'&&old(v.L)?null:' '+day(e.i),e.kind==='came'?null:[' ',el('span',{cls:'ft'},ts('n.fromto',{a:nf.format(e.was),b:nf.format(e.c)}))]),e.kind==='came'&&old(v.L)?null:msg(e.i));const lw=lastOf(v.L.w);if(!g.narrow&&e.kind==='left'&&e===ev[0]&&lw)n.append(el('div',{cls:'code tail','aria-hidden':'true'},...excerpt(lw[2],v.L.w,Math.floor((wd-24)/7.25)).map(z=>el('div',{},...cutLine(z,v.L.w)))));over.append(n);return{n,y:g.y(X[e.i]),h:n.offsetHeight,e}});
  /* push the notes apart: newest on top */
  let y=10;boxes.forEach(b=>{b.t=Math.max(y,b.y-13);y=b.t+b.h+10});let lim=g.H-8;for(let k=boxes.length-1;k>=0;k--){const b=boxes[k];if(b.t+b.h>lim)b.t=lim-b.h;lim=b.t-10}
  boxes.forEach(b=>{b.n.style.top=b.t+'px';const half=Math.max(b.e.c,b.e.was)*g.unit/2,s=x-8,yy=b.t+13,k=g.c[0]+half+5,m=Math.max(k+4,x-(g.narrow?16:44));
   lifeGLine([[k,b.y],[m,b.y],[s,yy]],g)});
 }else V.forEach((v,i)=>{if(!v.L)return;const L=v.L,c=g.c[i];const put=(txt,y)=>over.append(el('div',{cls:'note small',style:`inset-inline-start:${c}px;top:${y}px`},...txt));
  const y0=g.y(X[L.first]);put([el('b',{},T['n.'+cameAs(L)]),' ',old(L)?'':g.narrow?String(new Date(X[L.first]*1000).getUTCFullYear()):day(L.first)],Math.min(g.H-24,y0+5));
  if(!L.gone)now(L,c,g,v.part);
  if(L.gone)put([el('b',{},T['n.left']),' ',g.narrow?String(new Date(X[L.last[0]]*1000).getUTCFullYear()):day(L.last[0])],Math.max(4,g.y(X[L.last[0]])-28))})}
const lastOf=w=>{const a=B.about(w);return a?a.last:null};
const esc=w=>w.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
const cutLine=(z,w)=>{const p=z.split(new RegExp('(?<![\\p{L}\\p{N}_])('+esc(w)+')(?![\\p{L}\\p{N}_])','u'));return p.map(q=>q===w?el('mark',{},q):q).concat(z?[]:['\u00a0'])};
/* the lines as they are; when the word would be cut off, only its own line, moved so that the word is seen */
function excerpt(L,w,max){const k=L.findIndex(z=>cutLine(z,w).length>2);if(k<0)return L;const p=L[k].search(new RegExp('(?<![\\p{L}\\p{N}_])'+esc(w)+'(?![\\p{L}\\p{N}_])','u'));
 return p+w.length<=max?L:['…'+L[k].slice(Math.max(0,Math.min(L[k].length-max+1,p-Math.floor((max-w.length)/2))))]}
/* the newest count: beside the shape, or inside it when there is no room beside it */
function now(L,c,g,pale){const h=L.now*g.unit/2,e=el('div',{cls:'note at',style:`top:${g.sky+6}px;inset-inline-start:${c+h+10}px`},g.narrow&&F.length>1?nf.format(L.now):uses(L.now));over.append(e);
 if(c+h+10+e.offsetWidth>c+g.zone/2+4&&h*2>e.offsetWidth+12){e.classList.add('in');if(pale)e.classList.add('pale');e.style.insetInlineStart=c+'px'}}
function lifeGLine(p,g){leadG.append(sv('path',{d:p.map((q,i)=>(i?'L':'M')+g.px(q[0]).toFixed(1)+' '+q[1].toFixed(1)).join(''),fill:'none',stroke:'var(--on)','stroke-width':1.25,'stroke-opacity':.75}))}

/* ---- the story in one or two sentences ---- */
const first=L=>!shallow&&N>1&&L.first===0;  /* in the first change already: a project can be older than its history */
const old=L=>shallow&&L.first===0;  /* in a shallow copy nobody knows when such a word came */
/* gone is said of the files that are counted; when a word stands in another one, that is said, too */
const still=(L,w)=>{if(!L.gone)return[];const x=(B.about(L.w)||{}).still;return x?[' ',...t(x[0]?'s.still':'s.still0',{w,n:uses(x[0]),file:x[1]})]:P.uncounted_read?[]:[' ',...t('s.maybe',{w})]};
function sentence(L,W){const o=[],s=L.s,w=W||w_(L.w);
 if(old(L)){o.push(...(L.gone?t('s.oldgone',{w,date:day(L.last[0])}):t('s.old',{w,now:uses(L.now)})));return o}
 if(L.gone){const was=s[s.length-2][1],d=dur(X[L.first],X[L.last[0]]),date=day(L.last[0]);
  if(L.top===1&&!L.backs)o.push(...t('s.once',{w,dur:d,date}));else o.push(...t(was>1&&was===L.top||was>9?'s.cut':'s.faded',{w,dur:d,peak:uses(L.top),date}))}
 else if(L.top===1&&!L.backs)o.push(...t(first(L)?'s.firsth':'s.onceh',{w,date:day(L.first)}));
 else{o.push(...t(first(L)?'s.first':'s.here',{w,date:day(L.first),now:uses(L.now)}));if(L.top>L.now)o.push(' ',...t('s.top',{date:day(L.topI),peak:uses(L.top)}))}
 if(L.backs)o.push(' ',...t('s.back.'+pr.select(L.backs),{n:nf.format(L.backs)}));return o}
const QUARTER=7884000;
const asleep=TODAY-TL>QUARTER;
function pace(L,today=TODAY){/* the same rule as `pace` and `pace_on` in crates/core/src/ask.rs: the slowest and the fastest of the last four quarters, or null */
 if(asleep||X[0]>today-4*QUARTER||X[L.first]>today)return null;const at=t=>countAt(L,idx(t)),now=at(today),Q=[0,1,2,3].map(k=>at(today-(k+1)*QUARTER)-at(today-k*QUARTER)),lo=Math.min(...Q),hi=Math.max(...Q);
 return now<=0||lo<=0||Math.floor(now/lo)>80?null:[today+Math.floor(now*QUARTER/hi),today+Math.floor(now*QUARTER/lo)]}
const mon=t=>mf.format(new Date(t*1000));
/* two words of a story: is there a date to tell for the end of the first one? Without one the link to them shows their numbers */
const dated=ws=>{const L=ws.length===2&&life(ws[0]);return!!L&&!L.gone&&!!pace(L)};window.grepbackDated=dated;
function finish(A,Z){const a=w_(A.w),b=w_(Z.w);if(A.gone)return[...t('h.done',{a,date:day(A.last[0]),b,n:uses(Z.now)}),...still(A,w_(A.w))];
 const p=pace(A);if(p)return t('h.date',{n:nf.format(A.now),from:mon(p[0]),to:mon(p[1])});
 if(asleep)return t('h.old',{date:day(N-1)});
 /* lowest point so far: did it grow since then? */
 let low=A.s[0],after=false;A.s.forEach(s=>{if(s[0]>=A.topI&&(s[1]<=low[1]||low[0]<A.topI))low=s});
 if(A.now>low[1])return t('h.grew',{date:day(low[0]),a,x:nf.format(low[1]),y:nf.format(A.now)});
 const was=X[0]<=TODAY-4*QUARTER?countAt(A,idx(TODAY-4*QUARTER)):0;if(was>A.now)return t('h.slow',{a,x:nf.format(was),y:nf.format(A.now)});
 let k=A.s.length-1;return t('h.none',{n:nf.format(A.now),date:day(A.s[k][0])})}
/* The page knows single words, and of a large project not the rare ones. So "never" is said only when it is certain. */
const TIGHT=/[\u0e00-\u0eff\u1000-\u109f\u1780-\u17ff\u3005-\u3007\u3040-\u30ff\u31f0-\u31ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\uff66-\uff9f\u{20000}-\u{3ffff}]/u;
const single=x=>/^[\p{L}\p{M}\p{N}_\u200c]+$/u.test(x)&&new TextEncoder().encode(x).length<=100&&!(TIGHT.test(x)&&[...x].length>2);
const typed=w=>/^[\p{L}\p{N}_]+$/u.test(w)?w:w.includes("'")?'"'+w+'"':"'"+w+"'";
/* the same signs on the screen, written in another way */
const twins=x=>/^[\x00-\x7f]*$/.test(x)?[]:B.names().filter(w=>w!==x&&!/^[\x00-\x7f]*$/.test(w)&&w.normalize('NFC')===x.normalize('NFC'));
const SIDES=C.some(c=>c[3]);
/* The same rule as `is_secret` in crates/core/src/secret.rs: such a word is in no page. Other words can have stood as a password; those the
   page does not know, so it names them among the things that it did not look at. */
const KEYS=['AKIA','ASIA','AIza','ghp_','gho_','ghu_','ghs_','ghr_','github_pat_','glpat-','xoxb-','xoxp-','xoxa-','sk-','sk_live_','rk_live_','pk_live_','npm_','pypi-','eyJ','SG.','ya29.','sk_test_','rk_test_','pk_test_','whsec_','shpat_','dop_v1_','hf_','AGE-SECRET-KEY-'];
function secret(w){if(KEYS.some(k=>w.startsWith(k)&&/^[\w.-]{12,}$/.test(w.slice(k.length)))&&/\d/.test(w))return true;
 const n=w.length,c=r=>(w.match(r)||[]).length;if(n<20||/[^\x00-\x7f]/.test(w))return false;const d=c(/\d/g),u=c(/[A-Z]/g),l=c(/[a-z]/g);if(/^[\da-f]+$/i.test(w))return n>31&&n!==40&&n!==64&&d>0&&u+l>0;
 const kind=x=>/\d/.test(x)?1:/[A-Z]/.test(x)?2:0;let turns=0;for(let i=1;i<n;i++)if(kind(w[i])!==kind(w[i-1]))turns++;const words=w.split(/[^a-z]/).filter(x=>x.length>3).join('').length;
 return d>1&&u>1&&l>1&&turns*10>=n*4&&words*5<n*2||n>23&&d>3&&d+l===n&&turns*4>=n}
window.grepbackSecret=secret;
function never(x,main,side){const cmd=()=>el('bdi',{cls:'code',style:'font-size:.88em'},'grepback '+typed(short(x)));
 if(!single(x)){main.append(...t('s.phrase'),' ',cmd());return}
 const tw=twins(x);if(tw.length){main.append(...t('s.marks'),' ',...tw.slice(0,3).map(w=>el('button',{cls:'quiet',type:'button',on:{click:()=>set(F.indexOf(x),w,true)}},w)));return}
 if(P.hidden_keys&&secret(x)){main.append(...t('s.keys',{w:w_(x)}),' ',cmd());return}
 if(shallow){main.append(...t('s.nocopy',{w:w_(x),n:nf.format(N)}));return}
 const open=[P.left.length&&ts('o.files',{n:nf.format(P.left.length)}),SIDES&&T['o.sides'],P.unmerged&&T['o.open'],P.min_peak>1&&ts('o.rare',{n:nf.format(P.min_peak)}),P.hidden_keys&&x.length>5&&/\d/.test(x)&&/[a-z]/i.test(x)&&T['o.keys']].filter(Boolean);
 if(!open.length&&!P.only.length){main.append(...t('s.never',{w:w_(x)}));side.append(el('p',{},T['s.never2']));return}
 main.append(...t('s.notfound',{w:w_(x)}));if(open.length)side.append(el('p',{},T['s.open'],' ',open.join(rtl?'، ':', '),'. ',T['s.program'],' ',cmd()))
}
const told=ws=>{const x=P.tales.find(x=>x[lang]&&x.w.join(' ')===ws.join(' '));return x?x[lang].split(/(?<=\.)\s+/).filter(s=>!s.includes('{')).join(' '):''};
const owned=V=>V.every(v=>v.L&&!v.part&&!v.wait)?told(F):'';
function story(V){side.textContent='';const main=el('p',{cls:'story',id:'story'});side.append(main);const row=el('div',{cls:'row'});
 const one=F.length===1;
 const waits=V.some(v=>v.wait),lame=V.find(v=>v.bad&&v.L);
 if(waits){main.classList.add('dim');main.append(T['wait.part'])}
 else if(one){const v=V[0],x=F[0];if(!x)main.append(...t('s.empty'));
  else if(v.bad&&!v.L)main.append(T[v.bad]);
  else if(v.part){main.append(...t('s.part',{w:w_(v.L.w)}))}
  else if(!v.L)never(x,main,side)
  else{main.append(...sentence(v.L));const m=still(v.L,w_(v.L.w));if(m.length)side.append(el('p',{},...m.slice(1)))}
  let al=[];for(let k=x.length;x&&!al.length&&(k===x.length||k>=3&&!v.L);k--)al=begins(x.slice(0,k),v.L&&!v.part?400:9,k===x.length).filter(y=>!v.L||v.part||y.toLowerCase()===x.toLowerCase()).filter(y=>y!==x&&!(v.part&&y===v.L.w)).slice(0,5);
  if(v.part)al.unshift(v.L.w);
  if(al.length){const r=el('div',{cls:'also'},T.also,...al.slice(0,G.narrow?4:5).map(y=>el('button',{cls:'quiet',type:'button',dir:'auto',on:{click:()=>set(0,y,true)}},y)));side.append(r)}
 }else{const L=V.map(v=>v.L);
  if(L.every(Boolean)&&!V.some(v=>v.part)){
   if(ask)main.append(...finish(L[0],L[1]));
   else if(L.length===2&&L[0].gone&&L[1].gone)main.append(...t('c.gone',{a:w_(L[0].w),da:day(L[0].last[0]),b:w_(L[1].w),db:day(L[1].last[0])}));
   else if(L.length===2&&L[0].gone!==L[1].gone)main.append(...(L[0].gone?finish(L[0],L[1]):finish(L[1],L[0])));
   else if(L.length===2&&same(L[0],L[1]))main.append(...t('c.same',{a:w_(L[0].w),b:w_(L[1].w)}));
   else main.append(...t(L.length===2?'c.two':'c.three',{a:w_(L[0].w),na:uses(L[0].now),b:w_(L[1].w),nb:uses(L[1].now),...(L[2]?{c:w_(L[2].w),nc:uses(L[2].now)}:{})}));
   if(L.length===2&&!ask&&!L[0].gone&&!L[1].gone&&L[0].now<L[0].top*.8&&L[1].now>=L[1].top*.8&&pace(L[0]))row.append(el('button',{cls:'quiet',type:'button',on:{click:()=>{ask=true;go()}}},...t('h.ask',{a:w_(L[0].w)})));
   if(ask&&pace(L[0])){const e=pace(L[0],TODAY-4*QUARTER);side.append(el('p',{},T['h.how'],e?' '+ts('h.ago',{from:mon(e[0]),to:mon(e[1])}):''))}
  }else{const miss=F.filter((x,i)=>x&&!V[i].L),half=V.find(v=>v.part),b=V.find(v=>v.bad&&!v.L);if(b)main.append(T[b.bad]);else if(miss.length)never(miss[0],main,side);else if(half)main.append(...t('s.part',{w:w_(half.L.w)}));else main.append(...t('s.empty'))}}
 /* words with a sentence of their own: it stands below their numbers. Its parts with a number are left out here, the first sentence has them */
 const own=owned(V);if(own)main.after(el('p',{cls:'told'},own));
 if(lame&&!waits)side.append(el('p',{role:'alert'},T[lame.bad]));
 if(F.length<3)row.append(el('button',{cls:'quiet add',type:'button',on:{click:()=>{F.push('');ask=false;build();draw();inputs[F.length-1].focus()}}},T.add));side.append(row);
}
const same=(a,b)=>a.s.length===b.s.length&&a.s.every((x,i)=>x[0]===b.s[i][0]&&x[1]===b.s[i][1]);

/* ---- the fields: the word is the heading and the field ---- */
/* on a touch screen nothing blinks, so a sign says that one can write here */
const pen=()=>{const s=sv('svg',{viewBox:'0 0 24 24','aria-hidden':'true',class:'pen'});s.append(sv('path',{d:'M4 20l1-5L16 4l4 4L9 19zM14 6l4 4'}));return s};
/* words with a story are in the list for certain, also when their part is not here */
const TOLD=P.tales.flatMap(x=>x.w),TRY=[...new Set(['TODO',...P.tales.filter(x=>x.w.length===1).map(x=>x.w[0]),...TOLD])].filter(w=>w.length<13&&(life(w)||life(w)===undefined&&TOLD.includes(w)));
function ideas(){tries.textContent='';if(F.length>1)return;const l=TRY.filter(w=>w!==F[0]).slice(0,3);if(l.length)tries.append(T.try,...l.map(w=>el('button',{cls:'quiet',type:'button',on:{click:()=>choose(()=>{F.length=0;F.push(w)})}},w)))}
let inputs=[],sizes=[],rests=[],boxes=[],free=false;
function build(){fields.textContent='';inputs=[];sizes=[];rests=[];boxes=[];F.forEach((w,i)=>{
 const inp=el('input',{type:'text',value:w,spellcheck:'false',autocomplete:'off',autocapitalize:'off',autocorrect:'off',dir:'auto','aria-label':T[i?'field'+(i+1):'field'],'aria-describedby':'story',maxlength:'200',on:{input:()=>{free=false;F[i]=inp.value.trim();bad.delete(F[i]);ask=false;cutI=null;go(true)},keydown:e=>{const v=shown(F[i]);if(v.part&&(e.key==='Tab'&&!e.shiftKey||e.key==='Enter')){e.preventDefault();set(i,v.L.w)}},focus:()=>{free=false;inp.select()},
  /* a click chooses the whole word, so that typing takes its place; a second click sets the cursor. Chrome gives up
     a selection only after the click, so the look at it comes a moment later */
  click:()=>{if(!free)setTimeout(()=>{if(inp.selectionStart===inp.selectionEnd)inp.select()});free=true}}});
 const size=el('span',{cls:'size','aria-hidden':'true'}),rest=el('span',{cls:'rest','aria-hidden':'true',dir:'auto'});
 const box=el('div',{cls:'field',style:`--w:var(${COL[i]})`},el('div',{cls:'in'},size,rest,inp,pen(),F.length>1?el('button',{cls:'drop',type:'button','aria-label':ts('remove',{w}),on:{click:()=>{F.splice(i,1);ask=false;cutI=null;build();go()}}},'×'):null));
 fields.append(box);inputs.push(inp);sizes.push(size);rests.push(rest);boxes.push(box)})}
const ruler=D.createElement('canvas').getContext('2d');
function placeFields(V,g){const big=g.narrow?(F.length===1?60:44):F.length===1?116:F.length===2?84:70;let common=big,long=false;F.forEach((w,i)=>{const v=V[i];const full=v.part&&v.L.w.toLowerCase().startsWith(w.toLowerCase())&&v.L.w.startsWith(w)?v.L.w:w;
  ruler.font='800 100px Alyamama,Georgia,serif';const need=ruler.measureText(full||'MM').width/100;const box=!matchMedia('(pointer:coarse),(max-width:760px)').matches?0:F.length===1?48:36; /* the frame and the sign beside the word */
  const room=(F.length===1&&g.narrow?2*Math.min(g.c[0]-g.edge,g.W-g.edge-g.c[0]):g.zone*(F.length===1?1:.94)-(F.length>1&&!g.narrow?40:0))-box;const least=F.length>1?16:22;common=Math.min(common,Math.max(least,room/(need+.3)));boxes[i].classList.toggle('tight',F.length>1&&room/(need+.3)<least);if(/[^\u0000-\u024f\u1e00-\u1eff]/.test(full))common=Math.min(common,big*.78); /* Arabic, Chinese and others need more height */
  if(F.length===1&&room/(need+.3)<22)long=true;
  boxes[i].style.setProperty('--room',room+box+'px');boxes[i].style.insetInlineStart=g.c[i]+'px';
  sizes[i].textContent=full||'MM';rests[i].textContent='';boxes[i].classList.toggle('part',v.part);inputs[i].style.textAlign='center';
  if(full!==w){rests[i].append(w,el('b',{},full.slice(w.length)));inputs[i].style.textAlign='start'}});boxes.forEach(b=>b.style.setProperty('--fs',common.toFixed(1)+'px'));
 const own=owned(V);stage.className='stage n'+F.length+(own?' told':'')+(long?' long':'')+(ask?' ask':'');stage.style.setProperty('--sky',g.narrow?(F.length>1?'104px':'152px'):(F.length===1?(long?226:186)+(own?40:0):own?ask?286:262:ask?256:232)+'px')}
function set(i,w,step){if(step)choose(()=>{F[i]=w});else{F[i]=w;bad.delete(w);ask=false;cutI=null;inputs[i].value=w;go(true)}if(matchMedia('(pointer:fine)').matches)inputs[i].focus({preventScroll:true})}
let ht=0,st=0;function go(move){draw(move);bring();clearTimeout(ht);ht=setTimeout(()=>{address();below();clearTimeout(st);st=setTimeout(()=>{box('status').textContent=[...side.querySelectorAll('p')].map(p=>p.textContent).join(' ')},700)},move?220:0)}

/* ---- the cut through the layers: pointer, tap or arrow keys ---- */
function showCut(){const L=F.map(w=>life(w)).filter(Boolean);grab.setAttribute('aria-valuenow',cutI===null?N-1:cutI);const i=cutI===null?N-1:cutI;
 const line=L.map(l=>{const n=countAt(l,i);return(L.length>1?l.w+': ':'')+(n?uses(n):ts('r.none',{date:''}).replace(/^[:\s]+/,''))}).join(', ');
 grab.setAttribute('aria-valuetext',`${day(i)}: ${line}. ${C[i][2]}`.trim());
 ground.classList.toggle('cutting',cutI!==null);if(cutI===null)return;const y=G.y(X[i]);cut.style.top=y+'px';say.textContent='';
 say.append(el('div',{},el('b',{},day(i))));F.forEach((w,k)=>{const l=life(w);if(l){const n=countAt(l,i);say.append(el('div',{},L.length>1?w_(w):null,L.length>1?' ':null,n?uses(n):ts('r.none',{date:''}).replace(/^[:\s]+/,'')))}});
 say.append(C[i][2]?msg(i):'',el('div',{cls:'steps'},stepB('r.older',-1),stepB('r.newer',1)),el('div',{},link(i,true)));
 say.className='say '+(y>G.H/2?'up':'down');const s=F.length===1?G.notes-14:G.W-G.edge-Math.min(420,G.W*.6);say.style.insetInlineStart=(G.narrow?G.gut:s)+'px'}
const stepB=(k,d)=>el('button',{cls:'quiet',type:'button',tabindex:'-1',on:{pointerdown:e=>e.preventDefault(),click:()=>{const s=stepsOf(),x=d>0?s.find(v=>v>cutI):[...s].reverse().find(v=>v<cutI);if(x!==undefined){cutI=x;showCut()}}}},T[k]);
const stepsOf=()=>{const s=new Set();F.forEach(w=>{const l=life(w);if(l)l.s.forEach(x=>s.add(x[0]))});return[...s].sort((a,b)=>a-b)};
grab.addEventListener('pointermove',e=>{if(e.pointerType==='touch')return;const r=ground.getBoundingClientRect();cutI=idx(Math.min(T1,Math.max(T0,G.t(e.clientY-r.top))));showCut()});
grab.addEventListener('pointerleave',e=>{if(e.pointerType==='touch'||D.activeElement===grab)return;if(say.contains(e.relatedTarget))return;cutI=null;showCut()});
say.addEventListener('pointerleave',()=>{cutI=null;showCut()});
/* Safari does not say that the pointer has left a box when the button below it was drawn anew. A cut made with keys stays. */
let keys=false;D.addEventListener('pointermove',e=>{if(e.pointerType==='touch')return;if(ground.contains(e.target))keys=false;else if(cutI!==null&&!keys){cutI=null;showCut()}});
grab.addEventListener('click',e=>{const r=ground.getBoundingClientRect(),i=idx(Math.min(T1,Math.max(T0,G.t(e.clientY-r.top)))),s=stepsOf();let b=s[0]??i;s.forEach(x=>{if(Math.abs(G.y(X[x])-G.y(X[i]))<Math.abs(G.y(X[b])-G.y(X[i])))b=x});cutI=Math.abs(G.y(X[b])-G.y(X[i]))<14?b:i;showCut()});
grab.addEventListener('blur',()=>{cutI=null;showCut()});
grab.addEventListener('keydown',e=>{const s=stepsOf(),c=cutI===null?N:cutI;let k=null;if(e.key==='ArrowUp')k=s.find(x=>x>c)??N-1;else if(e.key==='ArrowDown')k=[...s].reverse().find(x=>x<c)??0;else if(e.key==='PageUp')k=idx(Math.min(T1,X[Math.min(c,N-1)]+365*86400));else if(e.key==='PageDown')k=idx(Math.max(T0,X[Math.min(c,N-1)]-365*86400));else if(e.key==='Home')k=0;else if(e.key==='End')k=N-1;else if(e.key==='Escape'){cutI=null;showCut();return}
 if(k!==null){e.preventDefault();keys=true;cutI=k;showCut()}});

/* ---- below the picture ---- */
function below(){const L=F.map(life).filter(Boolean);
 const tb=box('table');tb.textContent='';if(L.length===1){const l=L[0],max=300;tb.append(el('details',{},el('summary',{},...t('table',{n:nf.format(l.s.length)})),el('table',{},el('thead',{},el('tr',{},...['date','uses',P.public?'change':'msg'].map(k=>el('th',{scope:'col'},T['t.'+k])))),el('tbody',{},...l.s.slice().reverse().slice(0,max).map(([i,c])=>el('tr',{},el('td',{},day(i)),el('td',{cls:'num'},nf.format(c)),el('td',{},C[i][2]?[el('span',{dir:'auto'},C[i][2]),' ']:null,link(i)))))),l.s.length>max?el('p',{cls:'dim'},...t('t.more',{n:nf.format(max)})):null,P.public?el('p',{cls:'dim'},T['p.titles']):null))}
 const g=L.find(l=>l.gone&&B.about(l.w)),s=box('last');s.hidden=!g;s.textContent='';if(g&&P.public){const i=g.last[0];s.append(el('h2',{},T['last.why']),el('p',{},day(i),' ',ts('n.fromto',{a:nf.format(g.s[g.s.length-2][1]),b:'0'})),el('p',{cls:'dim'},T['p.lines'],' ',link(i,true)))}
 else if(g){const w=lastOf(g.w),i=g.last[0];s.append(el('h2',{},T.last));const left=el('div',{});
  if(w){const pre=el('pre',{cls:'code',tabindex:'0'});w[2].forEach((x,k)=>{pre.append(el('span',{cls:'n'},String(w[1]+k)));pre.append(...cutLine(x,g.w));pre.append('\n')});left.append(pre,el('p',{cls:'dim'},...t('last.in',{file:el('bdi',{cls:'code',style:'font-size:.9em'},w[0]),n:nf.format(w[1]+w[2].findIndex(z=>cutLine(z,g.w).length>2)) })))}
  else left.append(el('p',{},T['last.not']),el('pre',{cls:'code'},'grepback '+typed(g.w)+' --why'));
  if(w)left.append(el('p',{cls:'dim'},T['last.mail']));
  s.append(el('div',{cls:'lines'},left,el('div',{},el('h3',{},T['last.why']),el('p',{dir:'auto'},C[i][2]),el('p',{cls:'dim'},day(i),' ',link(i,true)),w&&w[3].length?[el('h3',{style:'margin-top:22px'},T['last.came']),el('ul',{cls:'chips'},...w[3].map(([x,n])=>el('li',{},el('button',{cls:'quiet',type:'button',on:{click:()=>{choose(()=>{F.length=0;F.push(g.w,x)});scrollTo({top:0})}}},x),' ',el('i',{},uses(n)))))]:null)))}}
/* the layers of a small picture */
function ground_(svgEl){const W=210,Hh=190,y=s=>8+(T1-s)/SPAN*(Hh-16);svgEl.setAttribute('viewBox',`0 0 ${W} ${Hh}`);svgEl.setAttribute('preserveAspectRatio','none');
 const top=css('top'),deep=css('deep'),A=[...LAY].reverse();A.forEach((b,i)=>{const y0=i?y(b.b):0,y1=i===A.length-1?Hh:y(b.a);svgEl.append(sv('rect',{x:0,y:y0,width:W,height:y1-y0+.5,fill:mix(top,deep,A.length<2?0:Math.pow(i/(A.length-1),.9))}))});return{W,Hh,y}}
function mini(svgEl,ws){const{W,y}=ground_(svgEl),pk=Math.max(...ws.map(w=>life(w).top)),u=Math.min(8,(W/ws.length*.84)/pk);
 ws.forEach((w,i)=>{const k=rtl?ws.length-1-i:i,cx=W/ws.length*(k+.5),l=life(w);gaps(l,y).forEach(([a,b])=>svgEl.append(sv('line',{x1:cx,x2:cx,y1:a,y2:b,style:`stroke:var(${COL[i]})`,'stroke-width':1.2,'stroke-dasharray':'1 5'})));svgEl.append(sv('path',{d:outline(l,cx,u,y,-1,2),style:`fill:var(${COL[i]})`}))})}
/* the small pictures: in a page in parts each one is drawn when somebody comes near it, so a first visit does not pay for them */
const near=(e,f)=>{const o=new IntersectionObserver(l=>{if(l.some(x=>x.isIntersecting)){o.disconnect();f()}},{rootMargin:'100px'});o.observe(e)};
let lost=false;let LOOK=P.tales.filter(x=>x.w.every(w=>life(w)!==null));
function look(){const u=box('look'),hide=()=>{u.closest('section').hidden=!LOOK.length};hide();u.textContent='';LOOK.forEach(x=>{const{w:ws,key,...own}=x,s=sv('svg',{'aria-hidden':'true'}),say=el('span',{cls:'say'}),p=new URLSearchParams();ws.forEach(w=>p.append('w',w));
 let link;const li=el('li',{},link=el('a',{href:'#'+p.toString()},el('span',{cls:'names'},...ws.map((w,i)=>el('bdi',{style:`color:var(${COL[i]})`},w))),s,say));u.append(li);
 const fill_=()=>{if(!ws.every(w=>life(w))){LOOK=LOOK.filter(y=>y!==x);li.remove();hide();return}mini(s,ws);if(dated(ws))link.href='#'+p.toString()+'&gone=';const l=life(ws[0]);say.append(...fill((own[lang]||T[key]).replace('{most}',T[l.now===l.top?'g.now':'g.most']),{n:nf.format(life(ws[0]).top),u:uses(life(ws[0]).top),k:uses(life(ws[0]).backs)}))};
 if(ws.every(w=>life(w)))fill_();else{ground_(s);near(li,()=>Promise.all(ws.map(w=>B.need(w))).then(()=>{s.textContent='';fill_()},e=>{if(ws.every(w=>life(w))){s.textContent='';fill_()}else{lost=true;say.append(T[trouble(e)])}}))}})}
/* What came and went since a version. A page in parts brings the answer for its newest versions with it (`since` in the head), because
   it does not have all words; the rule is the same. A row is [word, number], sorted; behind the rows stands how many there are. */
function between(a){const nw=[],gn=[],put=(A,f)=>{A.sort((p,r)=>r.files-p.files||f(r)-f(p));return[A.slice(0,18).map(l=>[l.w,f(l)]),A.length]};B.names().forEach(w=>{if(w.length>28||quiet(w))return;const l=life(w);if(l.first>a&&!l.gone)nw.push(l);else if(l.gone&&l.last[0]>a&&l.first<=a)gn.push(l)});return[...put(nw,l=>l.now),...put(gn,l=>l.s[l.s.length-2][1])]}
/* Many projects make their versions on a branch beside the main line. Then the date is the one on which that branch went off, and the page
   says so: a tag is [step, name] or [step, name, 1], a row of `since` has the same 1 at its end. */
function since(){const sel=box('since-sel'),known=P.since&&new Map(P.since.map(x=>[x[0],x.slice(2)])),tags=known?P.since.map(x=>[x[0],x[1],x[6]]):P.tags;if(!tags.length){box('since').hidden=true;return}tags.slice().reverse().forEach(([i,n,beside])=>{const d=mf.format(new Date(X[i]*1000));sel.append(el('option',{value:i},n+'  ('+(beside?ts('since.branch',{d}):d)+')'))});{const o=[...sel.options],i=o.findIndex(x=>+x.value<N-1&&X[+x.value]<T1-30*86400);sel.selectedIndex=Math.max(0,i)} /* the newest version that is a month old, so that something happened since */
 const put=(id,A,n)=>{const u=box(id);u.textContent='';if(!n)u.append(el('li',{},T['since.no']));A.forEach(([w,k])=>u.append(el('li',{},el('button',{cls:'quiet',type:'button',dir:'auto',on:{click:()=>{choose(()=>{F.length=0;F.push(w)});scrollTo({top:0})}}},w),' ',el('i',{},nf.format(k)))));if(n>A.length)u.append(el('li',{cls:'dim'},...t('since.rest',{n:nf.format(n-A.length)})))};
 const run=()=>{const a=+sel.value,[nw,n,gn,m]=known?known.get(a):between(a);put('new',nw,n);put('gone',gn,m)};sel.addEventListener('change',run);run()}

/* ---- the picture to pass on: 1200 x 630, drawn here, sent nowhere ---- */
function card(ws,o){o=o||{};const W=1200,Hh=630,k=o.scale||2,cv=D.createElement('canvas');cv.width=W*k;cv.height=Hh*k;const c=cv.getContext('2d');c.scale(k,k);const col=n=>css(n);const px=s=>rtl?W-s:s;
 const L=ws.map(life),sky=168,y=s=>sky+24+(T1-s)/SPAN*(Hh-sky-24-20);c.fillStyle=col('surface');c.fillRect(0,0,W,Hh);const A=[...LAY].reverse();
 A.forEach((b,i)=>{const y0=i?y(b.b):sky,y1=i===A.length-1?Hh:y(b.a);c.fillStyle=mix(col('top'),col('deep'),A.length<2?0:Math.pow(i/(A.length-1),.9));c.fillRect(0,y0,W,y1-y0+.6)});
 const F1='Alyamama,Georgia,serif';c.direction=rtl?'rtl':'ltr';c.textBaseline='middle';c.fillStyle=col('on');c.font='400 19px '+F1;c.textAlign='start';const st=[1,2,5,10,20,50].find(s=>s*(Hh-sky)/A.length>=26);
 A.forEach((b,i)=>{if(b.u==='y'?b.n%st===0:i%Math.ceil(26/((Hh-sky)/A.length))===0){const yy=((i?y(b.b):sky)+(i===A.length-1?Hh:y(b.a)))/2;c.fillText(b.name,px(36),Math.min(Hh-16,yy))}});
 const x0=130,x1=ws.length===1?690:W-36,z=(x1-x0)/ws.length,pk=Math.max(...L.map(l=>l.top)),u=Math.min(14,z*(ws.length>1?.66:.86)/pk);
 L.forEach((l,i)=>{const cx=px(x0+z*(i+.5));c.fillStyle=col('abc'[i]);c.save();c.beginPath();c.rect(0,sky,W,Hh);c.clip();c.fill(new Path2D(outline(l,cx,u,y,sky-2,3)));c.strokeStyle=col('abc'[i]);c.lineWidth=2;c.setLineDash([2,8]);c.lineCap='round';gaps(l,y).forEach(([a,b])=>{c.beginPath();c.moveTo(cx,a);c.lineTo(cx,b);c.stroke()});c.restore();c.setLineDash([]);
  let fs=ws.length===1?112:88;c.font=`800 ${fs}px ${F1}`;const m=c.measureText(l.w).width;if(m>z*1.0)fs*=z*1.0/m;c.font=`800 ${fs}px ${F1}`;c.textAlign='center';c.textBaseline='alphabetic';c.fillText(l.w,cx,sky-30)});
 const wrap=(s,x,yy,wd,lh,max)=>{const p=s.split(' ');let r='',n=0;for(let i=0;i<p.length;i++){const q=r?r+' '+p[i]:p[i];if(c.measureText(q).width>wd&&r){if(++n===max){while(c.measureText(r+'…').width>wd)r=r.slice(0,-1);c.fillText(r.trimEnd()+'…',x,yy);return yy+lh}c.fillText(r,x,yy);yy+=lh;r=p[i]}else r=q}c.fillText(r,x,yy);return yy+lh};
 c.textAlign='start';c.fillStyle=col('on');
 if(ws.length===1){const l=L[0],iso=lang==='ar'?'\u2068'+l.w+'\u2069':l.w;c.font='700 33px '+F1;let yy=wrap(sentence(l,iso).join(''),px(734),sky+66,430,43,7);if(l.gone){c.font='400 22px '+F1;const m=still(l,iso).slice(1).join('');if(m)yy=wrap(m,px(734),yy+6,430,30,3);if(C[l.last[0]][2])wrap('\u2068'+C[l.last[0]][2]+'\u2069',px(734),yy+14,430,30,3)}}
 else L.forEach((l,i)=>{const cx=x0+z*(i+.5);c.font='400 21px '+F1;c.textAlign='start';if(!l.gone)c.fillText(uses(l.now),px(cx+l.now*u/2+12),sky+24);c.textAlign='center';const yb=y(X[l.first])+20;if(yb<Hh-14){c.fillText(T['n.'+(first(l)?'first':'came')]+' '+day(l.first),px(cx),yb)}if(l.gone)c.fillText(T['n.left']+' '+day(l.last[0]),px(cx),y(X[l.last[0]])-18)});
 c.textBaseline='alphabetic';c.font='700 24px '+F1;c.fillStyle=col('ink');const one=ws.length===1,ax=one?px(W-36):px(36);c.textAlign=one?'end':'start';c.fillText(P.name,ax,one?58:44);c.font='400 19px '+F1;c.fillStyle=col('soft');c.fillText(T.name,ax,one?88:72);
 return cv}
/* for the small pages with their own preview (site/): await grepbackCard(['word']) gives the picture as a data address */
window.grepbackCard=async(words,scale=1)=>{const ws=[].concat(words).slice(0,3);await Promise.all(ws.map(w=>B.need(w)));const no=ws.filter(w=>!life(w));if(no.length||!ws.length)throw Error('not in this page: '+no.join(', '));await letters(ws.join(' '));return card(ws,{scale}).toDataURL('image/png')};
const letters=x=>D.fonts?Promise.all(['800 40px','400 18px','700 18px'].map(f=>D.fonts.load(f+' Alyamama',(rtl?'a\u0628':'a')+x))).catch(()=>{}):Promise.resolve();

/* ---- start ---- */
{const f=s=>(SPAN<90*86400?df:mf).format(new Date(s*1000)),a=f(T0),b=f(TL),n=n_('ch',N);box('facts').append(...t(a===b?'facts1':'facts',{n:P.all_changes?ts('facts.all',{n,all:nf.format(P.all_changes)}):n,a,b}))}
if(P.url)box('pname').href=P.url;D.title=P.name+' - '+T.name;
{const u=box('left'),by={};P.left.forEach(([f,r])=>(by[r]=by[r]||[]).push(f));for(const r in by){const all=by[r],n=r==='asked'?all.length:6;/* what somebody chose to leave out is named whole */u.append(el('li',{},T['out.'+r],': ',...all.slice(0,n).flatMap((f,i)=>[i?(rtl?'، ':', '):'',el('bdi',{cls:'code',style:'font-size:.88em'},f)]),all.length>n?[' ',...t('since.rest',{n:nf.format(all.length-n)})]:null))}if(!P.left.length)u.append(el('li',{},T['out.none']))}
if(P.only.length)box('notice').append(el('p',{cls:'notice'},T.only,' ',...P.only.flatMap((f,i)=>[i?(rtl?'، ':', '):'',el('bdi',{cls:'code',style:'font-size:.88em'},f)])));
if(P.public&&!WEB)box('notice').append(el('p',{cls:'dim public'},T['p.notice'],P.licence?' '+ts('p.licence',{l:P.licence}):null));
if(P.replaced)box('notice').append(el('p',{cls:'notice'},T['e.replaced']));
if(P.future)box('notice').append(el('p',{cls:'notice'},T['e.future']));
if(shallow)box('notice').append(el('p',{cls:'notice'},...t('e.shallow',{n:nf.format(N)}),' ',T['e.shallow2'],' ',el('bdi',{cls:'code',style:'font-size:.88em'},'git fetch --unshallow')));
/* a link into the own disk leads nobody anywhere, and shows the path of it */
if(location.protocol==='file:'){box('copy').hidden=true;box('hash').hidden=true}
box('copy').addEventListener('click',async e=>{const b=e.currentTarget,url=location.href.split('#')[0]+here();try{await navigator.clipboard.writeText(url)}catch(x){const a=el('textarea',{},url);D.body.append(a);a.select();D.execCommand('copy');a.remove()}b.textContent=T.copied;setTimeout(()=>b.textContent=T.copy,1800)});
box('save').addEventListener('click',()=>{const ws=drawable();if(!ws.length)return;const a=el('a',{download:ws.join('-').replace(/[^\p{L}\p{N}_-]/gu,'')+'.png',href:card(ws).toDataURL('image/png')});D.body.append(a);a.click();a.remove()});
const start=()=>{box('wait').remove();stage.append(surface,ground,side);build();draw();below();look();if(innerWidth>760&&matchMedia('(pointer:fine)').matches)inputs[0].focus({preventScroll:true})};
addEventListener('hashchange',()=>{known=location.hash;if(known!==hash()){fromHash();F.forEach(w=>bad.delete(w));cutI=null;build();go(true);scrollTo({top:0})}});
function depth(){const narrow=innerWidth<=760,h=Math.round(narrow?Math.max(420,Math.min(560,innerHeight*.62)):Math.max(460,innerHeight-ground.getBoundingClientRect().top-scrollY));if(h===deep)return false;deep=h;ground.style.setProperty('--depth',h+'px');return true}
/* the network is back: what did not come is asked for again */
addEventListener('online',()=>{if(bad.size){bad.clear();go(true)}if(lost){lost=false;look()}});
/* the first picture comes whole: with its word and with its letters */
fromHash();await Promise.all([Promise.race([letters(F.join('')),new Promise(r=>setTimeout(r,400))]),...F.filter(Boolean).map(w=>B.need(w).catch(e=>bad.set(w,trouble(e))))]);
start();depth();draw();since();H.dataset.ready='1';
letters(F.join('')).then(()=>{depth();draw();H.dataset.ready='2'});
/* the Arabic letters come only when somebody needs them; then the word is measured again */
if(D.fonts)D.fonts.addEventListener('loadingdone',()=>{if(H.dataset.ready==='2')draw()});
addEventListener('resize',()=>{depth();draw()});matchMedia('(prefers-color-scheme:dark)').addEventListener('change',()=>{draw();look()});
})();
