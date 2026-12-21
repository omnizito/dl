import {rpc} from './model'
export type Build={name:string,aspect:string,oath:string,weapon:string,armor:string,attributes:Record<string,number>,mantras:string[],talents:string[],notes:string}
export type Notebook={builds:Build[]}
/** Names follow the Attributes page of the Deepwoken Wiki. Rust accepts the same list. */
export const attributeGroups:[string,string[]][]=[
 ['Basic',['Strength','Fortitude','Agility','Intelligence','Willpower','Charisma']],
 ['Weapon',['Heavy Weapon','Medium Weapon','Light Weapon']],
 ['Attunement',['Flamecharm','Frostdraw','Thundercall','Galebreathe','Shadowcast','Ironsing','Bloodrend']]
]
const attributes=attributeGroups.flatMap(g=>g[1])
export const oaths=['Arcwarder','Bladeharper','Blightsurger','Blindseer','Chainwarden','Contractor','Dawnwalker','Fadetrimmer','Jetstriker','Linkstrider','Oathless','Saintsworn','Saltchemist','Silentheart','Soulbreaker','Starkindred','Visionshaper']
export const total=(b:Build)=>Object.values(b.attributes).reduce((a,n)=>a+n,0)
export const emptyBuild=(name:string):Build=>({name,aspect:'',oath:'',weapon:'',armor:'',attributes:{},mantras:[],talents:[],notes:''})
/** The open build, kept while the wiki covers the notebook. */
export const last={build:-1,pasted:''}

const CODE='DLB1-'
export function buildCode(b:Build){
 const bytes=new TextEncoder().encode(JSON.stringify(b))
 let s='';for(const c of bytes)s+=String.fromCharCode(c)
 return CODE+btoa(s).replace(/\+/g,'-').replace(/\//g,'_').replace(/=+$/,'')
}
/** Read a shared build. Unknown fields are ignored and every value is bounded. */
export function readBuildCode(code:string):Build{
 const body=code.trim().replace(/\s+/g,'')
 if(!body.startsWith(CODE))throw Error('Paste a build code that starts with '+CODE)
 if(body.length>120000)throw Error('This build code is too long')
 let d:Record<string,unknown>
 try{
  const raw=atob(body.slice(CODE.length).replace(/-/g,'+').replace(/_/g,'/'))
  d=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(Uint8Array.from(raw,c=>c.charCodeAt(0))))
  if(!d||typeof d!=='object'||typeof d.name!=='string')throw 0
 }catch{throw Error('This build code is damaged or incomplete')}
 const line=(v:unknown,n:number)=>typeof v==='string'?[...v.replace(/\p{Cc}+/gu,' ').trim()].slice(0,n).join(''):''
 const names=(v:unknown,n:number)=>Array.isArray(v)?v.map(x=>line(x,80)).filter(Boolean).slice(0,n):[]
 const values=(d.attributes??{}) as Record<string,unknown>
 return {name:line(d.name,60)||'Shared build',aspect:line(d.aspect,80),oath:line(d.oath,80),weapon:line(d.weapon,80),armor:line(d.armor,80),
  attributes:Object.fromEntries(attributes.flatMap(a=>{const n=Object.hasOwn(values,a)?values[a]:0;return typeof n==='number'&&Number.isInteger(n)&&n>0&&n<=100?[[a,n]]:[]})),
  mantras:names(d.mantras,60),talents:names(d.talents,200),notes:typeof d.notes==='string'?[...d.notes.replace(/[^\P{Cc}\n\t]/gu,'')].slice(0,4000).join(''):''}
}

// One writer at a time, always with the newest text. Survives leaving the page.
let waiting:Notebook|undefined,timer:ReturnType<typeof setTimeout>|undefined,writing=Promise.resolve(),failed:(e:unknown)=>void=()=>{}
function flush(){
 clearTimeout(timer)
 const next=waiting;waiting=undefined
 if(next)writing=writing.then(()=>rpc<void>('notebook',{save:next})).catch(e=>failed(e))
 return writing
}
export function save(book:Notebook,fail:(e:unknown)=>void){
 waiting=book;failed=fail
 clearTimeout(timer);timer=setTimeout(flush,400)
}
/** Resolves once pending edits are on disk. */
export const settled=flush
export const loadNotebook=async()=>{await flush();return rpc<Notebook>('notebook','load')}
