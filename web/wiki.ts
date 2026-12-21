// Turns wiki HTML into plain blocks. DOMParser documents are inert: scripts do not run and
// images do not load. Only text and links between wiki pages are kept.
export type Run={text:string,strong?:boolean,em?:boolean,page?:string}
export type Cell={head:boolean,span:number,runs:Run[]}
export type WikiBlock=
 |{kind:'heading',level:number,runs:Run[]}
 |{kind:'paragraph',runs:Run[]}
 |{kind:'item',depth:number,runs:Run[]}
 |{kind:'table',rows:Cell[][]}
 |{kind:'info',title:string,rows:{label:string,runs:Run[]}[]}
export type Hit={title:string,snippet:string}
export type WikiPage={title:string,html:string}
const drop='script,style,link,noscript,figure,img,svg,audio,video,iframe,input,button,sup.reference,.references,.mw-editsection,.toc,.navbox,.noprint,.gallery,.wikia-gallery,.mw-empty-elt,.pi-image-collection,.pi-image'
const blocks=new Set(['P','DIV','SECTION','UL','OL','DL','DT','DD','LI','TABLE','H1','H2','H3','H4','H5','H6','ASIDE','BLOCKQUOTE','CENTER','PRE','HR','ARTICLE','MAIN','DETAILS'])
const tabs='.tabber,.wds-tabber'
const parse=(html:string)=>new DOMParser().parseFromString(html,'text/html')
export const plain=(html:string)=>(parse(html).body.textContent??'').replace(/\s+/g,' ').trim()
/** Title of an article link, or undefined for other sites, files, categories and special pages. */
export function pageOf(href:string|null){
 const m=/^(?:https:\/\/deepwoken\.fandom\.com)?\/wiki\/([^?#]+)/.exec(href??'')
 if(!m)return
 try{const t=decodeURIComponent(m[1]).replace(/_/g,' ');return /^(File|Category|Special|User|Talk|Template|Help|Message Wall|User blog|MediaWiki|Module)[^:]*:/i.test(t)?undefined:t}catch{return}
}
function collect(node:Node,style:Omit<Run,'text'>,out:Run[]){
 if(node.nodeType===3){out.push({text:(node.textContent??'').replace(/\s+/g,' '),...style});return}
 if(!(node instanceof Element))return
 if(node.tagName==='BR'){out.push({text:' '});return}
 const next={...style}
 if(/^(B|STRONG|TH)$/.test(node.tagName))next.strong=true
 if(/^(I|EM)$/.test(node.tagName))next.em=true
 if(node.tagName==='A'){const page=pageOf(node.getAttribute('href'));if(page)next.page=page}
 const block=blocks.has(node.tagName)||node.tagName==='TD'||node.tagName==='TH'
 if(block)out.push({text:node.tagName==='LI'&&node.previousElementSibling?.tagName==='LI'?' · ':' '})
 node.childNodes.forEach(n=>collect(n,next,out))
 if(block)out.push({text:' '})
}
/** Join equal neighbours, collapse spaces and trim both ends. */
function tidy(raw:Run[]):Run[]{
 const out:Run[]=[]
 for(const r of raw){
  const last=out.at(-1)
  const text=!last||last.text.endsWith(' ')?r.text.replace(/^ +/,''):r.text
  if(!text)continue
  if(last&&last.strong===r.strong&&last.em===r.em&&last.page===r.page)last.text+=text
  else out.push({...r,text})
 }
 const last=out.at(-1)
 if(last){last.text=last.text.trimEnd();if(!last.text)out.pop()}
 return out
}
function runs(node:Node){const out:Run[]=[];node.childNodes.forEach(n=>collect(n,{},out));return tidy(out)}
const text=(r:Run[])=>r.map(x=>x.text).join('')
export function readWiki(html:string):WikiBlock[]{
 const doc=parse(html),out:WikiBlock[]=[]
 doc.querySelectorAll(drop).forEach(n=>n.remove())
 let pending:Run[]=[]
 const flush=()=>{const r=tidy(pending);pending=[];if(r.length)out.push({kind:'paragraph',runs:r})}
 const add=(b:WikiBlock)=>{flush();out.push(b)}
 const heading=(level:number,r:Run[])=>{if(r.length)add({kind:'heading',level,runs:r})}
 const list=(el:Element,depth:number)=>{
  for(const li of el.children){
   if(li.tagName==='UL'||li.tagName==='OL'){list(li,depth+1);continue}
   const inner=[...li.children].filter(c=>c.tagName==='UL'||c.tagName==='OL')
   const own=li.cloneNode(true) as Element
   for(const c of [...own.children])if(c.tagName==='UL'||c.tagName==='OL')c.remove()
   const r=runs(own)
   if(r.length)add({kind:'item',depth,runs:r})
   inner.forEach(c=>list(c,depth+1))
  }
 }
 const info=(el:Element)=>{
  const rows=[...el.querySelectorAll('.pi-data')].map(d=>({label:d.querySelector('.pi-data-label')?.textContent?.trim()??'',runs:runs(d.querySelector('.pi-data-value')??d)}))
  // Grouped values, such as health and posture side by side, pair a label row with a value row.
  for(const g of el.querySelectorAll('.pi-horizontal-group')){
   const labels=[...g.querySelectorAll('.pi-data-label')]
   ;[...g.querySelectorAll('.pi-data-value')].forEach((v,i)=>rows.push({label:labels[i]?.textContent?.trim()??'',runs:runs(v)}))
  }
  for(let i=rows.length;i--;)if(!rows[i].runs.length)rows.splice(i,1)
  if(rows.length)add({kind:'info',title:el.querySelector('.pi-title')?.textContent?.trim()??'',rows})
 }
 const walk=(node:Node)=>{
  if(!(node instanceof Element)){collect(node,{},pending);return}
  const tag=node.tagName
  if(node.matches('.portable-infobox'))return info(node)
  if(node.matches(tabs)){
   const at=(c:string)=>[...node.querySelectorAll(c)].filter(n=>n.parentElement?.closest(tabs)===node)
   const labels=at('.wds-tabs__tab'),panels=at('.wds-tab__content')
   flush()
   panels.forEach((p,i)=>{if(labels[i])heading(4,runs(labels[i]));p.childNodes.forEach(walk);flush()})
   if(panels.length)return
  }
  if(/^H[1-6]$/.test(tag))return heading(+tag[1],runs(node))
  if(tag==='UL'||tag==='OL'){flush();return list(node,0)}
  if(tag==='TABLE'){
   const rows=[...(node as HTMLTableElement).rows].map(r=>[...r.cells].map(c=>({head:c.tagName==='TH',span:Math.min(c.colSpan||1,20),runs:runs(c)}))).filter(r=>r.some(c=>text(c.runs)))
   if(rows.length)add({kind:'table',rows})
   return
  }
  if(blocks.has(tag)){flush();node.childNodes.forEach(walk);flush();return}
  if([...node.querySelectorAll('*')].some(c=>blocks.has(c.tagName))){node.childNodes.forEach(walk);return}
  collect(node,{},pending)
 }
 doc.body.childNodes.forEach(walk)
 flush()
 // A heading with nothing under it only held images or a removed box.
 return out.filter((b,i)=>b.kind!=='heading'||(out[i+1]&&!(out[i+1].kind==='heading'&&(out[i+1] as {level:number}).level<=b.level)))
}
