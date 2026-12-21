<script lang="ts">
 import {onMount} from 'svelte'
 import {attributeGroups,buildCode,emptyBuild,last,loadNotebook,oaths,readBuildCode,save,total,type Build,type Notebook} from './notebook'
 import {compare,key,readExport,type Character,type Side} from './compare'
 import Icon from './Icon.svelte'
 let {wiki,lookup,close,tell,ask}:{wiki:boolean,lookup:(term:string)=>void,close:()=>void,tell:(s:string,error?:boolean)=>void,ask:(title:string,fn:()=>void)=>void}=$props()
 let book=$state<Notebook>(),error=$state(''),name=$state(''),code=$state(''),importing=$state(false)
 let open=$state(-1),mantra=$state(''),talent=$state(''),source=$state<'code'|'export'>('code'),comparing=$state(!!last.pasted),pasted=$state(last.pasted)
 let build=$derived(book?.builds[open])
 let character=$derived.by<{who?:Character,error?:string}>(()=>{if(!pasted.trim())return {};try{return {who:readExport(pasted)}}catch(e){return {error:(e as Error).message}}})
 let result=$derived(build&&character.who?compare(build,character.who):undefined)
 const details=[['aspect','Aspect'],['oath','Oath'],['weapon','Weapon'],['armor','Armor']] as const
 onMount(()=>{void loadNotebook().then(b=>{book=b;open=last.build<b.builds.length?last.build:-1}).catch(e=>error=String(e))})
 function show(n:number){open=last.build=n;mantra=talent=''}
 function changed(){if(book)save($state.snapshot(book) as Notebook,e=>tell('Not saved. '+String(e),true))}
 function add(b:Build){
  if(!book)return
  if(book.builds.length>=100){tell('Up to 100 builds',true);return}
  book.builds.push(b);changed();show(book.builds.length-1)
 }
 function create(){
  const text=name.trim()
  if(!book||!text)return
  add(emptyBuild(text))
  name=''
 }
 function fromExport(text:string):Build{
  const c=readExport(text),names=(a:string[],n:number)=>[...new Map(a.map(x=>[key(x),x])).values()].slice(0,n)
  return {...emptyBuild(c.name),aspect:c.aspect,oath:c.oath,weapon:c.weapon,armor:c.outfit,talents:names(c.talents.filter(t=>t.source==='Owned').map(t=>t.name),200),mantras:names(c.mantras,60)}
 }
 /** A single-line field drops line breaks, so split pasted lists here. */
 function pasteList(e:ClipboardEvent,to:string[],limit:number){
  const text=e.clipboardData?.getData('text')??''
  if(/[\r\n]/.test(text.trim())){e.preventDefault();include(to,text,limit)}
 }
 function importCode(){try{add(source==='export'?fromExport(code):readBuildCode(code));code='';importing=false;tell('Build imported')}catch(e){tell((e as Error).message,true)}}
 function rename(target:{name:string},input:HTMLInputElement){const text=input.value.trim();if(text){target.name=text;changed()}else input.value=target.name}
 function points(b:Build,key:string,input:HTMLInputElement){
  const n=Math.min(100,Math.max(0,Math.trunc(+input.value||0)))
  if(n)b.attributes[key]=n;else delete b.attributes[key]
  input.value=n?String(n):'';changed()
 }
 /** Add one name, or several separated by commas. Returns the text left in the field. */
 function include(to:string[],text:string,limit:number){
  for(const t of text.split(/[,\r\n]+/).map(t=>t.trim().slice(0,80)).filter(Boolean))if(to.length<limit&&!to.some(x=>x.toLowerCase()===t.toLowerCase()))to.push(t)
  changed();return ''
 }
 function remove(){
  if(!book)return
  book.builds.splice(open,1);show(-1);changed()
 }
 function copy(b:Build){navigator.clipboard.writeText(buildCode($state.snapshot(b) as Build)).then(()=>tell('Copied build code')).catch(e=>tell(String(e),true))}
 const summary=(b:Build)=>[b.oath,b.weapon,total(b)?total(b)+' points':''].filter(Boolean).join(' · ')||'Empty build'
</script>
{#snippet btn(text:string,icon:string,fn:()=>void,variant='',disabled=false)}<button type="button" class={'btn '+variant} onclick={fn} {disabled}><Icon name={icon} size={16}/>{text}</button>{/snippet}
{#snippet names(label:string,values:string[],limit:number)}
 <div class="chips">{#each values as v,i}<span class="chip">{#if wiki}<button type="button" class="wikilink" title={'Search the wiki for '+v} onclick={()=>lookup(v)}>{v}</button>{:else}{v}{/if}<button type="button" class="chipx" aria-label={'Remove '+v} onclick={()=>{values.splice(i,1);changed()}}><Icon name="X" size={13}/></button></span>{/each}</div>
 {#if values.length>=limit}<small>Limit of {limit} {label.toLowerCase()} reached.</small>{/if}
{/snippet}
{#snippet group(title:string,values:string[],open:boolean)}
 <details {open}><summary>{title} · {values.length}</summary>
  {#if values.length}<div class="chips">{#each values as v}<span class="chip plain">{#if wiki}<button type="button" class="wikilink" onclick={()=>lookup(v)}>{v}</button>{:else}{v}{/if}</span>{/each}</div>{:else}<p>None</p>{/if}
 </details>
{/snippet}
{#snippet side(label:string,s:Side)}
 <div class="wikihead"><h3>{label}</h3><b>{s.have.length} / {s.have.length+s.missing.length}</b></div>
 {@render group('Missing',s.missing,true)}{@render group('Already have',s.have,false)}{@render group('Not in this build',s.extra,false)}
{/snippet}
<div class="wikibar">
 {@render btn(build?'Builds':'Modules','ArrowLeft',()=>build?show(-1):close())}
 {#if build}
  <span class="grow"></span>
  {@render btn('Compare','ArrowLeftRight',()=>{comparing=!comparing;if(!comparing)pasted=last.pasted=''})}
  {@render btn('Copy code','Share2',()=>copy(build!))}
  {@render btn('Duplicate','Copy',()=>{const b=$state.snapshot(build) as Build;add({...b,name:(b.name+' copy').slice(0,60)})})}
  {@render btn('Delete','Trash2',()=>ask('Delete build?',remove),'danger')}
 {/if}
</div>
{#if error}<p class="note problem">{error}</p>
{:else if !book}<p class="note">Loading…</p>
{:else if build}
 {#if comparing}
 <section class="pane book">
  <h3>Compare with your character</h3>
  <label class="field wide">Deepwoken character export<textarea rows="4" spellcheck="false" placeholder={'{"Talents":{…},"Mantras":[…]}'} bind:value={pasted} oninput={()=>last.pasted=pasted}></textarea></label>
  <small>Paste the text you copied from the game. DL compares names only and does not save or send this text.</small>
  {#if character.error}<p class="warn">{character.error}</p>{/if}
  {#if result&&character.who}
   <p><b>{character.who.name}</b>{character.who.level==null?'':' · Power '+character.who.level}{character.who.oath?' · '+character.who.oath:''}</p>
   {#if build.oath.trim()&&key(build.oath)!==key(character.who.oath)}<p class="warn">Different Oath. This build uses {build.oath}.</p>{/if}
   {#if !build.talents.length&&!build.mantras.length}<p class="warn">This build has no talents or mantras yet. Add them below to compare.</p>{/if}
   {@render side('Talents',result.talents)}
   {@render side('Mantras',result.mantras)}
   <small>Talents from your Oath, Origin, race, weapon or outfit count as owned.</small>
  {/if}
 </section>
 {/if}
 {#key open}
 <section class="pane book">
  <label class="field wide">Name<input type="text" maxlength="60" value={build.name} onchange={e=>rename(build!,e.currentTarget)}/></label>
  <div class="fields">{#each details as [key,label]}
   <label class="field">{label}<span class="withlink"><input type="text" maxlength="80" list={key==='oath'?'oaths':undefined} bind:value={build[key]} oninput={changed}/>{#if wiki&&build[key].trim()}<button type="button" class="icon" aria-label={'Search the wiki for '+build[key]} title="Search the wiki" onclick={()=>lookup((key==='oath'?'Oath: ':'')+build![key])}><Icon name="BookOpen" size={16}/></button>{/if}</span></label>
  {/each}</div>
  <datalist id="oaths">{#each oaths as o}<option value={o}></option>{/each}</datalist>
 </section>
 <section class="pane book">
  <div class="wikihead"><h3>Attributes</h3><b>{total(build)} points</b></div>
  {#each attributeGroups as [group,keys]}
   <small>{group}</small>
   <div class="points">{#each keys as k}<label>{k}<input type="number" min="0" max="100" placeholder="0" value={build.attributes[k]??''} onchange={e=>points(build!,k,e.currentTarget)}/></label>{/each}</div>
  {/each}
  <small>0 to 100 each. The wiki lists about 330 points at Power 20. DL does not check requirements.</small>
 </section>
 <section class="pane book">
  <h3>Mantras</h3>{@render names('Mantras',build.mantras,60)}
  <form class="addrow" onsubmit={e=>{e.preventDefault();mantra=include(build!.mantras,mantra,60)}}><input type="text" aria-label="Add mantra" placeholder="Add a mantra, or several separated by commas" bind:value={mantra} onpaste={e=>pasteList(e,build!.mantras,60)}/><button class="btn" disabled={!mantra.trim()}><Icon name="Plus" size={16}/>Add</button></form>
  <h3>Talents</h3>{@render names('Talents',build.talents,200)}
  <form class="addrow" onsubmit={e=>{e.preventDefault();talent=include(build!.talents,talent,200)}}><input type="text" aria-label="Add talent" placeholder="Add a talent, or several separated by commas" bind:value={talent} onpaste={e=>pasteList(e,build!.talents,200)}/><button class="btn" disabled={!talent.trim()}><Icon name="Plus" size={16}/>Add</button></form>
  <label class="field wide">Notes<textarea rows="5" maxlength="4000" bind:value={build.notes} oninput={changed}></textarea></label>
 </section>
 {/key}
{:else}
 <section class="pane book">
  <form class="addrow" onsubmit={e=>{e.preventDefault();create()}}>
   <input type="text" maxlength="60" aria-label="New build name" placeholder="New build name" bind:value={name}/>
   <button class="btn accent" disabled={!name.trim()}><Icon name="Plus" size={16}/>Create</button>
   {@render btn('Import code','ClipboardPaste',()=>{importing=!importing||source!=='code';source='code';code=''})}
   {@render btn('From game export','FileJson',()=>{importing=!importing||source!=='export';source='export';code=''})}
  </form>
  {#if importing}<form class="addrow" onsubmit={e=>{e.preventDefault();importCode()}}><input type="text" aria-label={source==='code'?'Build code':'Game export'} placeholder={source==='code'?'DLB1-…':'{"Talents":{…},"Mantras":[…]}'} spellcheck="false" bind:value={code}/><button class="btn" disabled={!code.trim()}>Import</button></form>{/if}
 </section>
 <section class="pane wikihits">
  {#each book.builds as b,i}<button type="button" onclick={()=>show(i)}><strong>{b.name}</strong><p>{summary(b)}</p></button>{:else}<p>No builds yet. Name one above, or import a code from a friend.</p>{/each}
 </section>
{/if}
