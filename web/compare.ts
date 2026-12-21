// Compares a planned build with the character export that Deepwoken itself copies to the
// clipboard. The user pastes that text. DL never reads it from the game.
export type Owned={name:string,source:string}
export type Character={name:string,level:number|null,oath:string,talents:Owned[],mantras:string[],aspect:string,weapon:string,outfit:string}
export type Side={have:string[],missing:string[],extra:string[]}
export type Plan={name:string,oath:string,talents:string[],mantras:string[]}
/** Spelling differences that do not change which card is meant. */
export const key=(s:string)=>s.normalize('NFKD').replace(/\p{M}/gu,'').toLowerCase().replace(/&/g,'and').replace(/[^\p{L}\p{N}]/gu,'')
const line=(v:unknown,n=80)=>typeof v==='string'?[...v.replace(/\p{Cc}+/gu,' ').trim()].slice(0,n).join(''):''
export function readExport(text:string):Character{
 if(text.length>500000)throw Error('This export is too long')
 let d:Record<string,unknown>
 try{d=JSON.parse(text.trim())}catch{throw Error('This is not a complete Deepwoken export. Copy it from the game again.')}
 if(!d||typeof d!=='object'||!d.Talents||typeof d.Talents!=='object')throw Error('No talents found. Paste the character export from Deepwoken.')
 // An empty Lua table is exported as [], a filled one as an object.
 const talents=Object.entries(Array.isArray(d.Talents)?{}:d.Talents as Record<string,unknown>).slice(0,1000)
  .map(([name,v])=>({name:line(name),source:line((v as {Source?:unknown}|null)?.Source)||'Owned'})).filter(t=>t.name)
 const mantras=(Array.isArray(d.Mantras)?d.Mantras:[]).slice(0,200).map(m=>line(m?.Mantra)||line(m?.DisplayName)).filter(Boolean)
 return {name:line(d.Name,60)||'Unnamed character',level:typeof d.Level==='number'?d.Level:null,oath:line(d.Oath),talents,mantras,
  aspect:line(d.Aspect),weapon:line((d.PrimaryWeapon as {Name?:unknown}|null)?.Name),outfit:line(d.Outfit)}
}
function sides(plan:string[],own:string[],extras=own):Side{
 const has=new Set(own.map(key)),wants=new Set(plan.map(key)),sort=(a:string[])=>[...new Map(a.map(x=>[key(x),x])).values()].sort((a,b)=>a.localeCompare(b))
 return {have:sort(plan.filter(p=>has.has(key(p)))),missing:sort(plan.filter(p=>!has.has(key(p)))),extra:sort(extras.filter(o=>!wants.has(key(o))))}
}
/** Talents given by an Oath, Origin, race, weapon or outfit count as owned but never as extra. */
export const compare=(plan:Plan,c:Character)=>({
 talents:sides(plan.talents,c.talents.map(t=>t.name),c.talents.filter(t=>t.source==='Owned').map(t=>t.name)),
 mantras:sides(plan.mantras,c.mantras)
})
