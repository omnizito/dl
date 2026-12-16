import registry from '../core/registry.json'
import {Channel,invoke,isTauri} from '@tauri-apps/api/core'
export {registry}
export type Group = typeof registry.items[number]
export type Flags = Record<string,string>
export type Profile = {name:string,flags:Flags}
export type Library = {profiles:Profile[],active:string,default:string}
export type Preferences = {
 theme:'Dark'|'Light'|'System', accent:string, intensity:number, blur:number,
 opaque:boolean,motion:boolean,performance:boolean,autoUpdate:boolean,tray:boolean,close:boolean,remember:boolean,notifications:boolean,startup:boolean,record:boolean,collapsed:boolean
}
export type Session = {time:number,pid:number,profile:string,api:string,version:string,duration:number,cpu:number|null,ram:number|null,flags:Flags,frames:number[],fps:number|null,low:number|null,lowPointOne:number|null}
export type Snapshot={
 library:Library,settings:Preferences,builtins:Profile[],path:string,custom:boolean,version:string,installed:string|null,latest:string|null,standard:string|null,
 status:string,hardware:Record<string,string>,log:string[],sessions:Session[],blocked:string[],checked:number|null,running:boolean,warning:string|null,appUpdates:boolean
}
export type Progress={phase:string,done?:number,total?:number,name?:string,speed?:number,attempt?:number,ended?:boolean,auto?:boolean,error?:string|null}
export async function subscribe(receive:(event:Progress)=>void){
 if(!isTauri())throw Error('Open DL from the Windows application to connect to the launcher.')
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
export const count=(f:Flags)=>groups.filter(g=>choice(g,f)>=0).length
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
