/* Reads the packed list of `grepback --page` (see crates/core/src/page.rs). No library, no server.
   await openPage(bytes) gives { head, changes: [[id, seconds, title, merge]], names: [], files: [], hits(i): [[change, count]], last: {}, still: {} } */
async function openPage(bytes){'use strict';
 const utf8=new TextDecoder();
 if(utf8.decode(bytes.subarray(0,16))!=='grepback page 2\n')throw Error('form');
 const size=new DataView(bytes.buffer,bytes.byteOffset).getUint32(16,true),base=20+size,head=JSON.parse(utf8.decode(bytes.subarray(20,base)));
 const open=async(at,n)=>new Uint8Array(await new Response(new Blob([bytes.subarray(base+at,base+at+n)]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer());
 /* small numbers: seven bits in each byte, the eighth says "there is more" */
 const reader=(b,i)=>{const number=()=>{let v=0,m=1,x;do{x=b[i++];v+=(x&127)*m;m*=128}while(x>127);return v};
  return{number,signed(){const v=number();return v%2?-(v+1)/2:v/2},take(n){return b.subarray(i,i+=n)},at:()=>i,more:()=>i<b.length}};
 const changes=[],names=[],files=[],where=[];
 for(const b of await Promise.all(head.step_blocks.map(x=>open(x[0],x[1])))){const r=reader(b,0);let s=0;
  while(r.more()){const id=Array.from(r.take(5),x=>x.toString(16).padStart(2,'0')).join('').slice(0,7);s+=r.signed();const merge=r.take(1)[0]===1;changes.push([id,s,utf8.decode(r.take(r.number())),merge])}}
 for(const b of await Promise.all(head.word_blocks.map(x=>open(x[1],x[2])))){const r=reader(b,0);let last=new Uint8Array(0);
  while(r.more()){const same=r.number(),rest=r.take(r.number()),k=new Uint8Array(same+rest.length);k.set(last.subarray(0,same));k.set(rest,same);last=k;
   names.push(utf8.decode(k.subarray(k.indexOf(0)+1)));files.push(r.number());where.push([b,r.at()]);
   for(let n=r.number();n>0;n--)if(r.number()%4>1)r.number()}}
 if(changes.length!==head.steps||names.length!==head.words)throw Error('the list is cut off');
 const hits=i=>{const r=reader(...where[i]),o=[];let at=0,sum=0;for(let n=r.number();n>0;n--){const v=r.number();at+=Math.floor(v/4);const by=v%4>1?r.number():1;sum+=v%2?-by:by;o.push([at,sum])}return o};
 const{last,still}=JSON.parse(utf8.decode(await open(head.last_block[0],head.last_block[1])));
 return{head,changes,names,files,hits,last,still}}
