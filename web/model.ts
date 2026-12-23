import registry from '../core/registry.json'
import {Channel,invoke,isTauri} from '@tauri-apps/api/core'
export {registry}
export type Group = typeof registry.items[number]
export type Flags = Record<string,string>
export type Profile = {name:string,flags:Flags}
export type Library = {profiles:Profile[],active:string,default:string}
export type Preferences = {
 theme:'Dark'|'Light'|'System', accent:string, intensity:number, blur:number,
 opaque:boolean,motion:boolean,performance:boolean,autoUpdate:boolean,tray:boolean,close:boolean,remember:boolean,notifications:boolean,startup:boolean,record:boolean,collapsed:boolean,deepbind:boolean,dlUpdates:boolean,seen:string,wiki:boolean,wikiKey:string,matchmaking:boolean,region:string
}
export type Session = {time:number,pid:number,profile:string,api:string,version:string,duration:number,cpu:number|null,ram:number|null,flags:Flags,frames:number[],fps:number|null,low:number|null,lowPointOne:number|null}
export type Snapshot={
 library:Library,settings:Preferences,builtins:Profile[],path:string,custom:boolean,version:string,installed:string|null,latest:string|null,standard:string|null,
 status:string,hardware:Record<string,string>,log:string[],sessions:Session[],blocked:string[],checked:number|null,running:boolean,warning:string|null,appUpdates:boolean,platform:string,globalKey:boolean,selfUpdate:boolean,deepbind:string|null,appUpdate:string|null,programs:{path:string,name:string,enabled:boolean}[]
}
export type Progress={phase:string,done?:number,total?:number,name?:string,speed?:number,attempt?:number,ended?:boolean,auto?:boolean,wiki?:boolean,error?:string|null}
export async function subscribe(receive:(event:Progress)=>void){
 if(!isTauri())throw Error('Open the DL application to connect to the launcher.')
 await invoke('subscribe',{events:new Channel<Progress>(receive)})
}
export async function rpc<T=unknown>(method:string,payload:unknown=null):Promise<T>{
 return invoke<T>('rpc',{request:{method,payload}})
}
export const groups=registry.items
const rendererGroups=groups.filter(g=>g.category==='Rendering')
export const api=(flags:Flags)=>rendererGroups.find(g=>choice(g,flags)>=0)?.label??'Automatic'
export function choice(g:Group,f:Flags){return g.options.findIndex(o=>o.values.every((v,i)=>f[g.ids[i]]===v))}
export function update(g:Group,f:Flags,index:number):Flags{
 const next={...f}
 if(index>=0&&rendererGroups.includes(g)){
   for(const renderer of rendererGroups) for(const id of renderer.ids) delete next[id]
 }
 for(const [i,id] of g.ids.entries()){
   if(index<0)delete next[id]
   else next[id]=g.options[index].values[i]
 }
 return next
}
export function selectRenderer(flags:Flags,group?:Group):Flags{
 if(group)return update(group,flags,0)
 const next={...flags}
 for(const renderer of rendererGroups) for(const id of renderer.ids) delete next[id]
 return next
}
export const equal=(a:Flags,b:Flags)=>Object.keys(a).length===Object.keys(b).length&&Object.keys(a).every(k=>a[k]===b[k])
/** Range groups are enabled when any identifier is present. Option groups need a complete tuple. */
export const active=(g:Group,f:Flags)=>g.range?g.ids.some(id=>id in f):choice(g,f)>=0
export const count=(f:Flags)=>groups.filter(g=>active(g,f)).length
export const allowlisted=new Set(groups.flatMap(g=>g.ids))
export const owner=(id:string)=>groups.find(g=>g.ids.includes(id))
/** Mirrors the Rust validation so the editor can explain a value before saving. */
export function problem(id:string,flags:Flags):string{
 const g=owner(id)
 if(!g)return 'Not on the Roblox allowlist. Roblox ignores it, so DL does not write it.'
 const value=flags[id]
 if(g.range){
  const [min,max]=g.range,n=Number(value)
  return /^-?\d+$/.test(value)&&String(n)===value&&n>=min&&n<=max?'':`Use a whole number from ${min} through ${max}.`
 }
 if(choice(g,flags)<0){
  const accepted=g.options.map(o=>o.values[g.ids.indexOf(id)]).filter((v,i,a)=>a.indexOf(v)===i)
  if(!accepted.includes(value))return 'Accepted values · '+accepted.join(', ')
  return 'Also requires '+g.ids.filter(other=>other!==id).join(', ')
 }
 if(id.startsWith('FFlagDebugGraphicsPrefer')&&Object.keys(flags).filter(k=>k.startsWith('FFlagDebugGraphicsPrefer')).length>1)return 'Choose one renderer preference.'
 return ''
}
const normalize=(v:unknown)=>typeof v==='boolean'?(v?'True':'False'):typeof v==='number'&&Number.isFinite(v)?String(v):typeof v==='string'?(/^(true|false)$/i.test(v.trim())?v.trim()[0].toUpperCase()+v.trim().slice(1).toLowerCase():v.trim()):null
/**
 * Accepts Froststrap and Bloxstrap style input: a JSON object, a DL profile, or single lines such as
 * "Name": "Value", Name=Value or Name: Value. Only allowlisted identifiers are kept.
 */
export function parseFlags(text:string){
 const found:Flags={},skipped:string[]=[],invalid:string[]=[]
 const take=(name:string,raw:unknown)=>{
  const value=normalize(raw)
  if(value===null||!/^[A-Za-z][A-Za-z0-9_]{0,127}$/.test(name)){invalid.push(name);return}
  if(allowlisted.has(name))found[name]=value;else skipped.push(name)
 }
 const body=text.trim()
 if(body.length>65536)throw Error('Input exceeds 64 KiB')
 let json:unknown
 try{json=JSON.parse(body.startsWith('{')?body:'{'+body.replace(/,\s*$/,'')+'}')}catch{json=undefined}
 if(json&&typeof json==='object'&&!Array.isArray(json)){
  const record=json as Record<string,unknown>
  const source=record.flags&&typeof record.flags==='object'&&typeof record.name==='string'?record.flags as Record<string,unknown>:record
  for(const [k,v] of Object.entries(source))take(k,v)
 }else{
  for(const line of body.split(/\r?\n/)){
   const clean=line.trim().replace(/,$/,'')
   if(!clean||clean==='{'||clean==='}'||clean.startsWith('//'))continue
   const m=/^"?([A-Za-z][A-Za-z0-9_]*)"?\s*(?:[:=]|\s)\s*"?(.*?)"?$/.exec(clean)
   if(m)take(m[1],m[2]);else invalid.push(clean.slice(0,40))
  }
 }
 return {flags:found,skipped,invalid}
}
export const lines=(f:Flags)=>Object.entries(f).map(([k,v])=>`${k}=${v}`).join('\n')
export const bytes=(n:number)=>(n/1048576).toFixed(1)+' MB'
export const desc:Record<string,string>={
 'Default':'Let Roblox choose all graphics settings.',
 'Competitive':'Keep high texture detail and request single sampling for combat.',
 'Balanced':'High texture detail with 2× MSAA.',
 'Maximum FPS':'Lowest reviewed texture tier and single sampling.',
 'Low-End PC':'Limit texture demand and let Roblox manage edge smoothing.',
 'Visual Quality':'Highest reviewed texture tier with 4× MSAA.',
 'Custom':'Start with the Player defaults and choose overrides.'
}
export const renderers=[
 ['Automatic','Let the Player choose a compatible renderer and fallback. Best starting point on all supported systems.','Default'],
 ['DirectX 11','Request D3D11 on a compatible Windows graphics driver. Mature support, but Roblox can ignore the request.','Preference'],
 ['DirectX 12','Modern low-level API for DX12 hardware. DL found no allowlisted Windows selector. Stability here is unknown.','Unsupported'],
 ['Vulkan','Request Vulkan on a compatible driver. The Player may fall back to another renderer.','Preference'],
 ['OpenGL','Request OpenGL on a compatible driver. The Player may fall back to another renderer.','Preference']
].map(([label,description,status])=>({label,description,status,group:rendererGroups.find(g=>g.label===label)}))
/** Share codes are DL1- plus base64url JSON of {n:name,f:flags}. Import validates them in Rust like a profile file. */
const SHARE='DL1-'
export function shareCode(p:Profile){
 const bytes=new TextEncoder().encode(JSON.stringify({n:p.name,f:p.flags}))
 return SHARE+btoa(String.fromCharCode(...bytes)).replace(/\+/g,'-').replace(/\//g,'_').replace(/=+$/,'')
}
export function readShareCode(code:string):string{
 const body=code.trim().replace(/\s+/g,'')
 if(!body.startsWith(SHARE))throw Error('Paste a DL profile code that starts with '+SHARE)
 if(body.length>16384)throw Error('This profile code is too long')
 let data:unknown
 try{
  const b64=body.slice(SHARE.length).replace(/-/g,'+').replace(/_/g,'/')
  data=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(Uint8Array.from(atob(b64),c=>c.charCodeAt(0))))
 }catch{throw Error('This profile code is damaged or incomplete')}
 const {n,f}=(data??{}) as {n?:unknown,f?:unknown}
 if(typeof n!=='string'||!f||typeof f!=='object'||Array.isArray(f))throw Error('This profile code is damaged or incomplete')
 return JSON.stringify({name:n,flags:f})
}

/** Release notes embedded by scripts/build.mjs, newest first. */
declare const __NOTES__:{version:string,text:string}[]
export type Inline={text:string,strong?:boolean,code?:boolean}
export type Block={kind:'heading'|'item'|'paragraph',parts:Inline[]}
export type Note={version:string,blocks:Block[]}
function inline(text:string):Inline[]{
 // Links keep only their text: the page never opens URLs.
 text=text.replace(/\[([^\]]+)\]\([^)]*\)/g,'$1')
 return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).filter(Boolean).map(t=>
  t.startsWith('**')&&t.endsWith('**')&&t.length>4?{text:t.slice(2,-2),strong:true}:t.startsWith('`')&&t.endsWith('`')&&t.length>2?{text:t.slice(1,-1),code:true}:{text:t})
}
export function readNotes(text:string):Block[]{
 const blocks:Block[]=[]
 for(const raw of text.split(/\n\s*\n/).flatMap(p=>/^\s*- /m.test(p)?p.split(/\n(?=- )/):[p])){
  const line=raw.replace(/\s*\n\s*/g,' ').trim()
  if(!line||line.startsWith('|'))continue
  if(line.startsWith('#'))blocks.push({kind:'heading',parts:inline(line.replace(/^#+\s*/,''))})
  else if(line.startsWith('- '))blocks.push({kind:'item',parts:inline(line.slice(2))})
  else blocks.push({kind:'paragraph',parts:inline(line)})
 }
 return blocks
}
export const notes:Note[]=(typeof __NOTES__==='undefined'?[]:__NOTES__).map(n=>({version:n.version,blocks:readNotes(n.text)}))
