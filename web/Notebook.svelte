<script lang="ts">
 import {onMount} from 'svelte'
 import {attributeGroups,buildCode,emptyBuild,last,loadNotebook,oaths,save,total,type Build,type Notebook} from './notebook'
 import {compare,key,type Side} from './compare'
 import {asCharacter,attributeChanges,readAny} from './builder'
 import Icon from './Icon.svelte'
 import Select from './Select.svelte'
 let {wiki,lookup,close,tell,ask}:{wiki:boolean,lookup:(term:string)=>void,close:()=>void,tell:(s:string,error?:boolean)=>void,ask:(title:string,fn:()=>void)=>void}=$props()
 let book=$state<Notebook>(),error=$state(''),name=$state(''),code=$state(''),importing=$state(false)
 let open=$state(-1),mantra=$state(''),talent=$state(''),comparing=$state(!!last.pasted),against=$state(-1),pasted=$state(last.pasted)
 let build=$derived(book?.builds[open])
 /** What the open build is compared with: a saved build, or the pasted text when `against` is -1. */
 let other=$derived.by<{who?:ReturnType<typeof readAny>,error?:string}>(()=>{
  const saved=against===open?undefined:book?.builds[against]
  if(saved)return {who:{build:saved}}
  if(!pasted.trim())return {}
  try{return {who:readAny(pasted)}}catch(e){return {error:(e as Error).message}}
 })
 let character=$derived(other.who?.character)
 let result=$derived(build&&other.who?compare(build,character??asCharacter(other.who.build)):undefined)
 let changes=$derived(build&&other.who&&!character?attributeChanges(build,other.who.build):[])
 const details=[['aspect','Aspect'],['oath','Oath'],['weapon','Weapon'],['armor','Armor']] as const
 onMount(()=>{void loadNotebook().then(b=>{book=b;open=last.build<b.builds.length?last.build:-1}).catch(e=>error=String(e))})
 function show(n:number){open=last.build=n;against=-1;mantra=talent=''}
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
 /** A single-line field drops line breaks, so split pasted lists here. */
 function pasteList(e:ClipboardEvent,to:string[],limit:number){
  const text=e.clipboardData?.getData('text')??''
  if(/[\r\n]/.test(text.trim())){e.preventDefault();include(to,text,limit)}
 }
 function importCode(){try{add(readAny(code).build);code='';importing=false;tell('Build imported')}catch(e){tell((e as Error).message,true)}}
 let file=$state<HTMLInputElement>()
 /** Imports the chosen file, or compares with it while a build is open. */
 async function openFile(){
  const chosen=file?.files?.[0]
  if(!chosen)return
  const large=chosen.size>500000,text=large?'':await chosen.text()
  file!.value=''
  if(large)tell('This file is too large for a build',true)
  else if(build)pasted=last.pasted=text
  else{code=text;importCode()}
 }
 const pastedLabel='Pasted text or file'
 let targets=$derived((book?.builds??[]).map((b,i)=>({i,text:i+1+'. '+b.name})).filter(t=>t.i!==open))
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
{#snippet side(label:string,s:Side,titles=['Missing','Already have','Not in this build'])}
 <div class="wikihead"><h3>{label}</h3><b>{s.have.length} / {s.have.length+s.missing.length}</b></div>
 {@render group(titles[0],s.missing,true)}{@render group(titles[1],s.have,false)}{@render group(titles[2],s.extra,titles[0]!=='Missing')}
{/snippet}
<input hidden type="file" accept=".json,.txt,application/json,text/plain" bind:this={file} onchange={openFile}/>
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
  <h3>Compare this build</h3>
  {#if targets.length}<div class="field wide">Compare with<Select label="Compare with" value={targets.find(t=>t.i===against)?.text??pastedLabel} options={[pastedLabel,...targets.map(t=>t.text)]} change={v=>against=targets.find(t=>t.text===v)?.i??-1}/></div>{/if}
  {#if against<0}
   <label class="field wide">Text to compare<textarea rows="4" spellcheck="false" placeholder="Character export, Deepwoken Builder JSON or DLB1-… code" bind:value={pasted} oninput={()=>last.pasted=pasted}></textarea></label>
   <div>{@render btn('Open file','Upload',()=>file?.click())}</div>
   <small>Use the character export you copied from the game, a DL build code, or the file from Download JSON on a Deepwoken Builder build. DL does not save or send it.</small>
  {/if}
  {#if other.error}<p class="warn">{other.error}</p>{/if}
  {#if result&&other.who}
   {@const them=other.who.build}
   <p><b>{them.name}</b>{character?.level==null?'':' · Power '+character.level}{them.oath?' · '+them.oath:''}</p>
   {#if build.oath.trim()&&key(build.oath)!==key(them.oath)}<p class="warn">Different Oath. This build uses {build.oath}.</p>{/if}
   {#if !build.talents.length&&!build.mantras.length}<p class="warn">This build has no talents or mantras yet. Add them below to compare.</p>{/if}
   {#if character}
    {@render side('Talents',result.talents)}
    {@render side('Mantras',result.mantras)}
    <small>Talents from your Oath, Origin, race, weapon or outfit count as owned.</small>
   {:else}
    <div class="wikihead"><h3>Attributes</h3><b>{total(build)} / {total(them)} points</b></div>
    {#if changes.length}<div class="points">{#each changes as c}<span class="versus">{c.name}<b>{c.here} → {c.there}</b></span>{/each}</div>{:else}<small>Same attributes in both builds.</small>{/if}
    {@const titles=['Only in this build','In both builds','Only in '+them.name]}
    {@render side('Talents',result.talents,titles)}
    {@render side('Mantras',result.mantras,titles)}
   {/if}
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
   {@render btn('Import build','ClipboardPaste',()=>{importing=!importing;code=''})}
  </form>
  {#if importing}
   <form class="addrow" onsubmit={e=>{e.preventDefault();importCode()}}><input type="text" aria-label="Build to import" placeholder="DLB1-… code, Deepwoken Builder JSON or character export" spellcheck="false" bind:value={code}/><button class="btn" disabled={!code.trim()}>Import</button>{@render btn('Open file','Upload',()=>file?.click())}</form>
   <small>From Deepwoken Builder: open the build on the site, choose Download JSON, then open that file here.</small>
  {/if}
 </section>
 <section class="pane wikihits">
  {#each book.builds as b,i}<button type="button" onclick={()=>show(i)}><strong>{b.name}</strong><p>{summary(b)}</p></button>{:else}<p>No builds yet. Name one above, or import a code from a friend.</p>{/each}
 </section>
{/if}
