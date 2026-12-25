// Reads builds from other places into the notebook: a DL code, the character export that
// Deepwoken copies, or the file from Download JSON in Deepwoken Builder. The user supplies it.
// DL never contacts the Builder.
import {key,readExport,type Character} from './compare'
import {attributeGroups,emptyBuild,readBuildCode,type Build} from './notebook'
const attributes=attributeGroups.flatMap(g=>g[1])
type Data=Record<string,unknown>
const object=(v:unknown):Data=>v&&typeof v==='object'&&!Array.isArray(v)?v as Data:{}
const line=(v:unknown,n=80)=>typeof v==='string'?[...v.replace(/\p{Cc}+/gu,' ').trim()].slice(0,n).join(''):''
/** The Builder writes None for an empty choice. */
const choice=(v:unknown)=>{const s=line(v);return /^none$/i.test(s)?'':s}
const unique=(a:string[],n:number)=>{const seen=new Set<string>();return a.filter(x=>x&&!seen.has(key(x))&&seen.add(key(x))).slice(0,n)}
const names=(v:unknown,n:number)=>unique((Array.isArray(v)?v:[]).slice(0,1000).map(x=>line(typeof x==='string'?x:object(x).name)),n)

export const isBuilder=(d:Data)=>!!d.attributes&&typeof d.attributes==='object'&&!!d.stats&&typeof d.stats==='object'
export function readBuilder(d:Data):Build{
 const stats=object(d.stats),meta=object(stats.meta),groups=object(d.attributes),b=emptyBuild(line(stats.buildName,60)||'Deepwoken Builder build')
 // The Builder groups attributes and shortens the weapon names, such as "Heavy Wep.".
 for(const group of Object.values(groups))for(const [name,v] of Object.entries(object(group))){
  const known=attributes.find(a=>a===name.replace(/ Wep\.?$/,' Weapon')),n=Math.min(100,Math.trunc(Number(v)))
  if(known&&n>0)b.attributes[known]=n
 }
 const text=(v:unknown)=>typeof v==='string'?v.replace(/\r\n?/g,'\n').replace(/[^\P{Cc}\n\t]/gu,'').trim():''
 // Details without a field of their own go in the notes.
 const extra=[['Origin',choice(meta.Origin)],['Murmur',choice(meta.Murmur)],['Bell',choice(meta.Bell)],['Offhand',choice(d.offhand)],['Enchant',choice(d.enchant)],
  ['Boons',[choice(stats.boon1),choice(stats.boon2)].filter(Boolean).join(', ')],['Flaws',[choice(stats.flaw1),choice(stats.flaw2),choice(stats.flaw3)].filter(Boolean).join(', ')],
  ['Traits',Object.entries(object(stats.traits)).slice(0,10).filter(([,n])=>typeof n==='number'&&n>0).map(([t,n])=>line(t)+' '+n).join(', ')]]
  .filter(x=>x[1]).map(x=>x.join(': ')).join('\n')
 return {...b,aspect:choice(meta.Race),oath:choice(meta.Oath),armor:choice(meta.Outfit),
  weapon:choice(Array.isArray(d.weapons)?d.weapons.filter(w=>typeof w==='string').join(', '):d.weapons),
  talents:names(d.talents,200),mantras:names(d.mantras,60),
  notes:[...[text(stats.buildDescription),text(object(d.content).notes),extra].filter(Boolean).join('\n\n')].slice(0,4000).join('')}
}
const fromCharacter=(c:Character):Build=>({...emptyBuild(c.name),aspect:c.aspect,oath:c.oath,weapon:c.weapon,armor:c.outfit,
 talents:unique(c.talents.filter(t=>t.source==='Owned').map(t=>t.name),200),mantras:unique(c.mantras,60)})

/** A build seen as something to compare with. Every talent in it counts. */
export const asCharacter=(b:Build):Character=>({name:b.name,level:null,oath:b.oath,talents:b.talents.map(name=>({name,source:'Owned'})),mantras:b.mantras,aspect:b.aspect,weapon:b.weapon,outfit:b.armor})
/** `character` is set only for a game export, `build` always. */
export function readAny(text:string):{build:Build,character?:Character}{
 const t=text.trim()
 if(t.startsWith('DLB1-'))return {build:readBuildCode(t)}
 if(/^(https?:\/\/)?(www\.)?deepwoken\.co\//i.test(t))throw Error('DL cannot open Deepwoken Builder links. Open the link, choose Download JSON there, then open that file here.')
 if(t.length>500000)throw Error('This text is too long')
 let d:Data|undefined
 try{d=object(JSON.parse(t))}catch{throw Error('DL cannot read this text. Use a complete DL code, game export or Deepwoken Builder JSON file.')}
 for(const v of [d,object(d.data),object(d.build)])if(isBuilder(v))return {build:readBuilder(v)}
 const character=readExport(t)
 return {build:fromCharacter(character),character}
}
/** Attributes that differ between two builds. */
export const attributeChanges=(a:Build,b:Build)=>attributes.flatMap(name=>{const x=a.attributes[name]??0,y=b.attributes[name]??0;return x===y?[]:[{name,here:x,there:y}]})
