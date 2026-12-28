/* The page as one file: the packed list stands in the page itself, so everything is there from the start. */
async function openBook(){const{head,changes,blocks,last,still}=await openFile(Uint8Array.from(atob(document.getElementById('data').textContent.trim()),x=>x.charCodeAt(0)));document.getElementById('data').remove();
 const own=(o,w)=>Object.hasOwn(o,w)?o[w]:null,b=makeBook(head,changes,head.word_blocks.map(x=>x[0]),{get:w=>({last:own(last,w),still:own(still,w)})},Infinity);blocks.forEach((x,i)=>b.add(i,x));return b}
