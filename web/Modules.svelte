<script lang="ts">
 import {tick} from 'svelte'
 import {rpc,type Snapshot,type Preferences} from './model'
 import {plain,readWiki,type Hit,type Run,type WikiBlock,type WikiPage} from './wiki'
 import Notebook from './Notebook.svelte'
 import Icon from './Icon.svelte'
 import Select from './Select.svelte'
 import Switch from './Switch.svelte'
 let {snap,preference,busy,open,tool,use,close,show,tell,ask}:{snap:Snapshot,preference:(patch:Partial<Preferences>)=>void,busy:boolean,open:number,tool:string,use:(tool:string)=>void,tell:(s:string,error?:boolean)=>void,ask:(title:string,fn:()=>void)=>void,close:()=>void,show:()=>void}=$props()
 const keys=['F2','F4','F6','F7','F8','F10','Ctrl+Shift+K','Off']
 type View={title:string,blocks:WikiBlock[]}
 let q=$state(''),hits=$state.raw<Hit[]>(),view=$state.raw<View>(),trail=$state<string[]>([]),error=$state(''),loading=$state(false)
 let field=$state<HTMLInputElement>(),top=$state<HTMLElement>()
 const cache=new Map<string,View>()
 let ticket=0
 // Every press of the wiki key raises "open", so the search field gets focus again.
 $effect(()=>{if(open)void tick().then(()=>{field?.focus();field?.select()})})
 async function load<T>(work:()=>Promise<T>,done:(v:T)=>void){
  const mine=++ticket
  loading=true;error=''
  try{const v=await work();if(mine===ticket)done(v)}
  catch(e){if(mine===ticket)error=String(e)}
  finally{if(mine===ticket)loading=false}
 }
 function search(){
  const term=q.trim()
  if(term)void load(()=>rpc<Hit[]>('wiki',{search:term}),v=>{hits=v.map(h=>({title:h.title,snippet:plain(h.snippet)}));view=undefined;trail=[]})
 }
 /** Search from a build and open the page when its title matches. */
 function lookup(term:string){
  q=term.slice(0,100);view=undefined;hits=undefined;trail=[];show()
  void load(()=>rpc<Hit[]>('wiki',{search:q}),v=>{
   hits=v.map(h=>({title:h.title,snippet:plain(h.snippet)}))
   const exact=hits.find(h=>h.title.toLowerCase()===q.trim().toLowerCase())
   if(exact)read(exact.title)
  })
 }
 function read(title:string,back=false){
  void load(async()=>{
   const known=cache.get(title)
   if(known)return known
   const page=await rpc<WikiPage>('wiki',{page:title})
   const next={title:page.title,blocks:readWiki(page.html)}
   if(cache.size>=30)cache.delete(cache.keys().next().value!)
   cache.set(title,next)
   return next
  },v=>{if(view&&!back)trail=[...trail,view.title];view=v;void tick().then(()=>top?.closest('main')?.scrollTo({top:0}))})
 }
 function back(){
  const last=trail.at(-1)
  if(last){trail=trail.slice(0,-1);read(last,true)}
  else if(view){ticket++;loading=false;error='';view=undefined}
  else close()
 }
</script>
{#snippet inline(parts:Run[])}{#each parts as r}{#if r.page}<button type="button" class="wikilink" class:strong={r.strong} onclick={()=>read(r.page!)}>{r.text}</button>{:else if r.strong}<b>{r.text}</b>{:else if r.em}<em>{r.text}</em>{:else}{r.text}{/if}{/each}{/snippet}
{#if open&&snap.settings.wiki}
 <div class="wikibar" bind:this={top}>
  <button class="btn" type="button" onclick={back}><Icon name="ArrowLeft" size={16}/>{view||trail.length||tool?'Back':'Modules'}</button>
  <form class="search" onsubmit={e=>{e.preventDefault();search()}}><Icon name="Search" size={17}/><input type="search" bind:this={field} bind:value={q} aria-label="Search the wiki" placeholder="Search the Deepwoken Wiki" maxlength="100"/></form>
  <button class="btn accent" type="button" onclick={search} disabled={!q.trim()||loading}>Search</button>
 </div>
 <div aria-live="polite">{#if loading}<p class="note">Loading…</p>{:else if error}<p class="note problem">{error}</p>{/if}</div>
 {#if view}
  <article class="pane wiki">
   <div class="wikihead"><h2>{view.title}</h2><button class="btn" type="button" onclick={()=>rpc('wiki',{open:view!.title}).catch(e=>error=String(e))}><Icon name="ArrowUpRight" size={16}/>Open in browser</button></div>
   {#each view.blocks as b}
    {#if b.kind==='heading'}<svelte:element this={b.level<=2?'h3':'h4'}>{@render inline(b.runs)}</svelte:element>
    {:else if b.kind==='paragraph'}<p>{@render inline(b.runs)}</p>
    {:else if b.kind==='item'}<div class="wikiitem" style:margin-left={b.depth*18+'px'}><span aria-hidden="true">•</span><span>{@render inline(b.runs)}</span></div>
    {:else if b.kind==='info'}<dl class="wikiinfo">{#each b.rows as r}<div><dt>{r.label}</dt><dd>{@render inline(r.runs)}</dd></div>{/each}</dl>
    {:else}<div class="wikitable"><table><tbody>{#each b.rows as row}<tr>{#each row as c}{#if c.head}<th colspan={c.span}>{@render inline(c.runs)}</th>{:else}<td colspan={c.span}>{@render inline(c.runs)}</td>{/if}{/each}</tr>{/each}</tbody></table></div>{/if}
   {:else}<p>This page has no text DL can show. Open it in the browser.</p>{/each}
   <small>Text from the Deepwoken Wiki on Fandom, written by its contributors · CC BY-SA. Images are not shown.</small>
  </article>
 {:else if hits}
  <section class="pane wikihits">
   {#each hits as h}<button type="button" onclick={()=>read(h.title)}><strong>{h.title}</strong>{#if h.snippet}<p>{h.snippet}</p>{/if}</button>
   {:else}<p>No pages found.</p>{/each}
  </section>
 {:else if !loading&&!error}<p class="note">Search for a mantra, weapon, armor, location or boss.</p>{/if}
{:else if tool==='builds'}
 <Notebook wiki={snap.settings.wiki} {lookup} close={()=>use('')} {tell} {ask}/>
{:else}
 <section class="pane settings">
  <div class="setting"><div class="module"><Icon name="Hammer" size={22}/><div><strong>Build notebook</strong><p>Keep your builds: attributes, Oath, weapon, mantras, talents and notes. Import builds from Deepwoken Builder, share one with a code, and compare it with your character or another build.</p></div></div><button class="btn accent" type="button" onclick={()=>use('builds')}>Open builds</button></div>
  <div class="setting"><div class="module"><Icon name="BookOpen" size={22}/><div><strong>Deepwoken Wiki</strong><p>Search and read the community wiki inside DL. Text only, without ads or scripts. Searches go to deepwoken.fandom.com.</p></div></div><Switch label="Deepwoken Wiki" checked={snap.settings.wiki} change={v=>preference({wiki:v})} disabled={busy}/></div>
  {#if snap.settings.wiki}
   {#if snap.globalKey}<div class="setting"><div><strong>Wiki key</strong><p>Works while you play. Press it to open the wiki and again to go back to the game. DL must stay open or in the tray.</p></div><Select label="Wiki key" value={snap.settings.wikiKey} options={keys} change={v=>preference({wikiKey:v})}/></div>
   {:else}<div class="setting stack"><strong>Wiki key</strong><p>Wayland does not let DL register a key. In the keyboard settings of your desktop, add a shortcut that runs DL with <b>--wiki</b>. It opens the wiki while you play and puts it away again. DL must stay open or in the tray.</p></div>{/if}
   {#if snap.settings.close&&(snap.settings.wikiKey!=='Off'||!snap.globalKey)}<p class="warn">Close after launching is on, so the key stops working once Deepwoken starts.</p>{/if}
   <div class="setting"><strong>Open the wiki</strong><button class="btn accent" type="button" onclick={show}><Icon name="BookOpen" size={17}/>Open wiki</button></div>
  {/if}
 </section>
{/if}
