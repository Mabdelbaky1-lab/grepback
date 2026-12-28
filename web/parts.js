/* The page for the web: beside it lie `head.json` and files with blocks. It loads the head and all changes, then only the files with
   the words that somebody looks at. A file is named after its content, so an old and a new one can never be mixed, and a damaged one
   is noticed: it gives an error, never a wrong number. */
const sha=(()=>{const K=[],I=[],part=x=>(x-Math.floor(x))*4294967296|0;for(let n=2;K.length<64;n++){let p=true;for(let k=2;k*k<=n;k++)if(n%k===0)p=false;if(p){if(I.length<8)I.push(part(Math.sqrt(n)));K.push(part(Math.cbrt(n)))}}
 return b=>{const n=((b.length+72)>>6)<<6,d=new Uint8Array(n);d.set(b);d[b.length]=128;const v=new DataView(d.buffer);v.setUint32(n-8,Math.floor(b.length/536870912));v.setUint32(n-4,b.length*8>>>0);const h=I.slice(),w=new Int32Array(64),r=(x,k)=>x>>>k|x<<32-k;
  for(let o=0;o<n;o+=64){for(let i=0;i<16;i++)w[i]=v.getInt32(o+i*4);for(let i=16;i<64;i++){const x=w[i-15],y=w[i-2];w[i]=w[i-16]+(r(x,7)^r(x,18)^x>>>3)+w[i-7]+(r(y,17)^r(y,19)^y>>>10)}
   let[a,b,c,e,f,g,j,k]=h;for(let i=0;i<64;i++){const t=k+(r(f,6)^r(f,11)^r(f,25))+(f&g^~f&j)+K[i]+w[i]|0,u=(r(a,2)^r(a,13)^r(a,22))+(a&b^a&c^b&c)|0;k=j;j=g;g=f;f=e+t|0;e=c;c=b;b=a;a=t+u|0}
   [a,b,c,e,f,g,j,k].forEach((x,i)=>h[i]=h[i]+x|0)}
  return h.map(x=>(x>>>0).toString(16).padStart(8,'0')).join('')}})();
/* get(name) gives {status, bytes}. words: the first ones to bring; without them those of the head */
async function openParts(get,words){'use strict';
 const load=async name=>{let r;try{r=await get(name)}catch(e){throw Error('failed')}if(r.status!==200)throw Error(r.status===404&&name!=='head.json'?'form':'failed');return r.bytes};
 const read=await load('head.json');let head;try{head=JSON.parse(utf8.decode(read))}catch(e){throw Error('failed')}
 if(head.form!==2||head.parts!==true)throw Error('form');
 const files=new Map(),file=n=>{if(!files.has(n)){const p=(async()=>{const name=head.files[n],b=await load(name+'.bin');if(sha(b).slice(0,16)!==name.slice(2))throw Error('failed');return b})();files.set(n,p);p.catch(e=>{if(e.message!=='form')files.delete(n)})}return files.get(n)};
 const block=async([n,at,size])=>{const b=await file(n);try{return await unpack(b.subarray(at,at+size))}catch(e){throw Error('failed')}};
 const steps=Promise.all(head.step_blocks.map(block));
 const ends=head.last_blocks.map(x=>bytesOf(x[0])),lines=ends.map(()=>null);
 const last=w=>{const k=bytesOf(low(w)+'\0'+w);let i=ends.length;while(i>0&&order(ends[i-1],k)>0)i--;return i-1};
 const book=makeBook(head,[],head.word_blocks.map(x=>x[0]),{
  get(w){const i=last(w);if(i<0)return{last:null,still:null};const x=lines[i];return x?{last:Object.hasOwn(x.last,w)?x.last[w]:null,still:Object.hasOwn(x.still,w)?x.still[w]:null}:undefined},
  async need(w){const i=last(w);if(i>=0&&!lines[i])lines[i]=JSON.parse(utf8.decode(await block(head.last_blocks[i].slice(1))))}},2,async i=>readWords(await block(head.word_blocks[i].slice(1))));
 (words&&words.length?words:words?head.start:[]).forEach(w=>book.need(w).catch(()=>{}));
 book.changes=readSteps(await steps);if(book.changes.length!==head.steps)throw Error('failed');return book}
async function openBook(words){const base=document.documentElement.dataset.web;if(location.protocol==='file:')throw Error('disk');
 return openParts(async name=>{const r=await fetch(base+name,{cache:name==='head.json'?'no-cache':'force-cache'});return{status:r.status,bytes:r.ok?new Uint8Array(await r.arrayBuffer()):null}},words)}
