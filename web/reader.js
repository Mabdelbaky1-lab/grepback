/* Reads the packed list of `grepback --page` (see crates/core/src/page.rs). No library, no server.
   await openPage(bytes) gives { head, changes: [[id, seconds, title, merge, ten digits of the id]], names: [], files: [], hits(i): [[change, count]], last: {}, still: {} } */
const unpack=async b=>new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer());
/* small numbers: seven bits in each byte, the eighth says "there is more" */
const reader=(b,i)=>{const number=()=>{let v=0,m=1,x;do{x=b[i++];v+=(x&127)*m;m*=128}while(x>127);return v};
 return{number,signed(){const v=number();return v%2?-(v+1)/2:v/2},take(n){return b.subarray(i,i+=n)},at:()=>i,more:()=>i<b.length}};
const utf8=new TextDecoder(),bytesOf=x=>new TextEncoder().encode(x);
const readSteps=blocks=>{const o=[];for(const b of blocks){const r=reader(b,0);let s=0;
 while(r.more()){const id=Array.from(r.take(5),x=>x.toString(16).padStart(2,'0')).join('');s+=r.signed();const merge=r.take(1)[0]===1;o.push([id.slice(0,7),s,utf8.decode(r.take(r.number())),merge,id])}}return o};
const readWords=b=>{const names=[],files=[],where=[],r=reader(b,0);let last=new Uint8Array(0);
 while(r.more()){const same=r.number(),rest=r.take(r.number()),k=new Uint8Array(same+rest.length);k.set(last.subarray(0,same));k.set(rest,same);last=k;
  names.push(utf8.decode(k.subarray(k.indexOf(0)+1)));files.push(r.number());where.push(r.at());
  for(let n=r.number();n>0;n--)if(r.number()%4>1)r.number()}
 return{b,names,files,where}};
const readHits=(b,at)=>{const r=reader(b,at),o=[];let i=0,sum=0;for(let n=r.number();n>0;n--){const v=r.number();i+=Math.floor(v/4);const by=v%4>1?r.number():1;sum+=v%2?-by:by;o.push([i,sum])}return o};
async function openFile(bytes){'use strict';
 if(utf8.decode(bytes.subarray(0,16))!=='grepback page 2\n')throw Error('form');
 const size=new DataView(bytes.buffer,bytes.byteOffset).getUint32(16,true),base=20+size,head=JSON.parse(utf8.decode(bytes.subarray(20,base))),open=(at,n)=>unpack(bytes.subarray(base+at,base+at+n));
 const changes=readSteps(await Promise.all(head.step_blocks.map(x=>open(x[0],x[1])))),blocks=(await Promise.all(head.word_blocks.map(x=>open(x[1],x[2])))).map(readWords);
 if(changes.length!==head.steps||blocks.reduce((n,b)=>n+b.names.length,0)!==head.words)throw Error('the list is cut off');
 return{head,changes,blocks,...JSON.parse(utf8.decode(await open(head.last_block[0],head.last_block[1])))}}
async function openPage(bytes){'use strict';const{blocks,...p}=await openFile(bytes),all=k=>blocks.flatMap(b=>b[k]),where=blocks.flatMap(b=>b.where.map(at=>[b.b,at]));
 return{...p,names:all('names'),files:all('files'),hits:i=>readHits(...where[i])}}

/* ---- the words as the page asks for them; some blocks may not be there yet ----
   word(w): {files, hits}, null when it is surely not in the list, undefined when its block is not there
   near(x): the names that begin like x. about(w): {last, still} of a word that is gone, or undefined
   need(w): brings what is missing; fails with 'form' or 'failed'. ready(w): nothing is missing. came: called when words came */
/* lower case sign by sign, as the program does it */
const low=w=>/^[\x00-\x7f]*$/.test(w)?w.toLowerCase():Array.from(w,c=>c.toLowerCase()).join('');
/* the order of bytes, which is not the order of texts in JavaScript */
const order=(a,b)=>{const n=Math.min(a.length,b.length);for(let i=0;i<n;i++)if(a[i]!==b[i])return a[i]-b[i];return a.length-b.length},byKey=(a,b)=>order(bytesOf(a),bytesOf(b));
function makeBook(head,changes,keys,about,reach,bring){'use strict';
 const first=keys.map(bytesOf),blocks=keys.map(()=>null),at=new Map(),lower=[];
 const place=(list,k)=>{let a=0,b=list.length;while(a<b){const m=(a+b)>>1;order(list[m],k)<=0?a=m+1:b=m}return Math.max(0,a-1)};
 const from=k=>place(first,bytesOf(k+'\0')),to=k=>place(first,Uint8Array.of(...bytesOf(k),255));
 /* all ways to write the word in large and small letters */
 const group=w=>{const k=low(w),o=[];for(let i=from(k),e=to(k+'\0');i<=e;i++)o.push(i);return o};
 const forms=w=>/^[\x00-\x7f]*$/.test(w)?[w]:[...new Set([w,w.normalize('NFC'),w.normalize('NFD')])];
 const wants=w=>{const g=group(w);if(g.some(i=>!blocks[i])||at.has(w))return g;const i=from(low(w));return[...new Set([...forms(w).flatMap(group),i,Math.min(i+1,keys.length-1)])]};
 const add=(i,x)=>{if(blocks[i])return;blocks[i]=x;x.names.forEach((n,k)=>at.set(n,[x,k]))};
 const word=w=>{const x=at.get(w);return x?{files:x[0].files[x[1]],hits:readHits(x[0].b,x[0].where[x[1]])}:group(w).every(i=>blocks[i])?null:undefined};
 const gone=w=>{const x=word(w);return x&&!x.hits[x.hits.length-1][1]};
 const ready=w=>wants(w).every(i=>blocks[i])&&(!gone(w)||about.get(w)!==undefined);
 const book={head,changes,add,word,ready,came:null,about:about.get,
  names:()=>blocks.flatMap(b=>b?b.names:[]),
  near(x){const k=low(x),o=[];for(let i=from(k),e=Math.min(to(k),i+reach-1);i<=e&&o.length<4000;i++){if(!blocks[i])continue;for(const[n,l]of(lower[i]=lower[i]||blocks[i].names.map(n=>[n,low(n)])))if(l.startsWith(k))o.push(n)}return o},
  async need(w){for(let n=0;n<3&&!ready(w);n++){const m=wants(w).filter(i=>!blocks[i]);if(m.length){await Promise.all(m.map(async i=>add(i,await bring(i))));if(book.came)book.came()}else await about.need(w)}}};return book}
