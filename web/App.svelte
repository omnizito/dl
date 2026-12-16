<script lang="ts">
 import {onMount,tick} from 'svelte'
 import {rpc,subscribe,api,bytes,choice,count,desc,equal,groups,registry,renderers,selectRenderer,update,type Group,type Snapshot,type Library,type Profile,type Flags,type Progress,type Preferences} from './model'
 import Icon from './Icon.svelte'
 import Select from './Select.svelte'
 import Switch from './Switch.svelte'
 import Diagnostics from './Diagnostics.svelte'
 const pages=['Home','FastFlags','Graphics','Optimization','Profiles','Diagnostics','Settings']
 const icons=['House','Flag','Monitor','Gauge','Layers','Activity','Settings']
 const sub=['','Review allowlisted local settings and preview the exact JSON.','Choose a renderer preference and adjust image quality.','Tune visual workload while preserving gameplay cues.','Choose what DL applies to the dedicated Player.','Inspect this PC and compare recorded sessions.','Make DL work the way you play.']
 const categories=[...new Set(groups.map(g=>g.category))]
 const appearance=['Dark','Light','System']
 const optimization:Record<string,string>={texture:'Reduce texture workload',msaa:'Reduce edge sampling',dpi:'Render at native resolution',fullscreen:'Alternate fullscreen behavior'}
 let page=$state(0),snap=$state<Snapshot>(),failure=$state(''),message=$state(''),problem=$state(false),busy=$state(false),progress=$state<Progress>(),hidden=$state(false)
 let q=$state(''),category=$state('All categories'),filter=$state('All settings'),section=$state('General'),compare=$state('Balanced')
 let draft=$state<Flags>({}),modal=$state(''),input=$state(''),dialog:HTMLDialogElement,upload:HTMLInputElement,main:HTMLElement,after:()=>void=()=>{}
 let right=$derived(snap?.library.profiles.find(p=>p.name===compare)?.flags??{})
 let original=$derived(snap?.library.profiles.find(p=>p.name===snap?.library.active))
 let names=$derived(snap?.library.profiles.map(p=>p.name)??[])
 let prefs=$derived(snap?.settings)
 let status=$derived(progress?.phase||(snap?.running?'Dedicated Player running':snap?.status??'Not installed'))
 let dirty=$derived(!equal(draft,original?.flags??{}))
 let quiet=$derived(prefs?.performance||prefs?.motion||hidden||snap?.running)
 let filtered=$derived(groups.filter(g=>[g.category,g.label,g.description,...g.ids].join(' ').toLowerCase().includes(q.trim().toLowerCase())&&(category==='All categories'||category===g.category)&&(
 filter==='All settings'||filter==='Enabled'&&choice(g,draft)!==-1||filter==='Supported'&&!reason(g)||filter==='Unsupported'&&!!reason(g)||filter==='Modified'&&choice(g,draft)!==choice(g,original?.flags??{}))))
 let timer:ReturnType<typeof setTimeout>
 function tell(s:string,error=false){if(!error&&prefs?.notifications===false)return;clearTimeout(timer);message=s;problem=error;timer=setTimeout(()=>message='',error?11000:4100)}
 function fail(e:unknown){tell(e instanceof Error?e.message:String(e),true)}
 async function refresh(replace=false){
  const next=await rpc<Snapshot>('snapshot')
  snap=next
  if(replace)draft={...next.library.profiles.find(p=>p.name===next.library.active)?.flags}
  if(!next.library.profiles.some(p=>p.name===compare))compare='Balanced'
 }
 function win(action:string){
   if(action==='quit'&&dirty){ask('Discard unsaved changes?',()=>void rpc('window','quit').catch(fail));return}
   void rpc('window',action).catch(fail)
 }
 async function command(method:string,payload:unknown=null){
   if(busy)return
   if(method==='launch'&&dirty){ask('Save before launching',()=>saveDraft(true));return}
   busy=true
   try{
    await saving
    const result=await rpc<string>(method,payload)
    progress=undefined
    await refresh()
    if(result)tell(result)
    if(method==='launch'&&snap?.running){
     if(prefs?.close)win('quit')
     else if(prefs?.tray)win('tray')
    }
   }catch(e){progress=undefined;fail(e);await refresh().catch(()=>{})}
   finally{busy=false}
 }
 async function start(){
  try{
   failure=''
   await subscribe(receive)
   await refresh(true)
   if(snap?.warning)tell(snap.warning,true)
   if(await rpc<boolean>('direct'))await command('launch')
   else if(snap?.installed&&prefs?.autoUpdate&&!snap.running)await command('auto')
  }catch(e){failure=String(e)}
 }
 function receive(v:Progress){
    if(v.phase==='hidden'||v.phase==='visible'){hidden=v.phase==='hidden';return}
    if(v.ended){progress=undefined;refresh().catch(fail);if(v.error)fail(v.error);else tell('Dedicated Player closed');return}
    if(v.error){fail(v.error);return}
    if(v.auto){if(busy||snap?.running||dialog.open)tell('Finish the current task before launching.',true);else void command('launch');return}
    if(busy)progress=v
 }
 onMount(()=>{void start()})
 function reason(g:Group){return g.reason||(g.ids.some(id=>snap?.blocked.includes(id))?'Missing from the last successful allowlist check.':'')}
 function set(g:Group,n:number){if(n<0||!reason(g))draft=update(g,draft,n)}
 function go(n:number){page=n;main?.scrollTo({top:0});if(n===5)refresh().catch(fail)}
 function ask(kind:string,fn:()=>void,value=''){
  input=value;modal=kind;after=fn
  void tick().then(()=>{dialog?.showModal();dialog?.querySelector('input')?.select()})
 }
 function accept(){dialog.close();modal='';after()}
 async function saveLibrary(next:Library,text=''){
   if(busy)return false
   busy=true
   try{
    await saving
    await rpc('library',next)
    if(snap)snap.library=next
    draft={...next.profiles.find(p=>p.name===next.active)!.flags}
    if(text)tell(text)
    return true
   }catch(e){fail(e);return false}finally{busy=false}
 }
 function choose(name:string){if(!snap||name===original?.name)return
   const change=()=>saveLibrary({...snap!.library,active:name})
   if(dirty)ask('Discard unsaved changes?',change);else void change()
 }
 async function saveDraft(launch=false){
  if(!snap||!original)return
  const active=original.name==='Default'?'Custom':original.name
  if(original.name==='Default'&&Object.keys(snap.library.profiles[6].flags).length&&!equal(snap.library.profiles[6].flags,draft)){
    ask('Replace Custom?',()=>commitDraft(active,launch));return
  }
  await commitDraft(active,launch)
 }
 async function commitDraft(active:string,launch:boolean){
   if(!snap)return
   const profiles=snap.library.profiles.map(p=>p.name===active?{name:p.name,flags:{...draft}}:p)
   if(await saveLibrary({...snap.library,profiles,active},'Saved '+active)&&launch){await tick();await command('launch')}
 }
 function add(name:string,flags:Flags){
   if(!snap)return
   void saveLibrary({...snap.library,active:name,profiles:[...snap.library.profiles,{name,flags:{...flags}}]},'Profile created')
 }
 function changeProfile(action:string){
  if(!snap||!original)return
  const lib=snap.library,old=original.name
  if(action==='New profile'||action==='Duplicate profile')ask(action,()=>add(input.trim(),action==='New profile'?{}:draft),action==='New profile'?'':old+' copy')
  if(action==='Rename profile')ask(action,()=>{
    const active=input.trim()
    void saveLibrary({...lib,active,default:lib.default===old?active:lib.default,profiles:lib.profiles.map(p=>p.name===old?{name:active,flags:p.flags}:p)})
  },old)
  if(action==='Delete profile?')ask(action,()=>saveLibrary({...lib,active:'Default',default:lib.default===old?'Default':lib.default,profiles:lib.profiles.filter(p=>p.name!==old)}))
  if(action==='Restore built-in profiles?')ask(action,()=>saveLibrary({...lib,profiles:[...snap!.builtins,...lib.profiles.slice(snap!.builtins.length)]},'Built-in profiles restored'))
 }
 async function loadFile(){
  const file=upload.files?.[0];upload.value=''
  if(!file)return
  try{
   if(file.size>65536)throw Error('Profile exceeds 64 KiB')
   const p=await rpc<Profile>('import',await file.text())
   ask('Import profile',()=>add(input.trim(),p.flags),names.includes(p.name)?p.name+' copy':p.name)
  }catch(e){fail(e)}
 }
 let saving=Promise.resolve()
 function preference(patch:Partial<Preferences>){
  if(!snap||busy)return
  const next={...snap.settings,...patch}
  if(next.close&&next.tray){if(patch.tray)next.close=false;else next.tray=false}
  if(next.close)next.record=false
  snap.settings=next
  saving=saving.then(()=>rpc<void>('settings',next)).catch(async e=>{fail(e);await refresh().catch(fail)})
 }
 function shine(e:PointerEvent){
   if(quiet)return
   const el=(e.target as HTMLElement)?.closest?.('.launch,.pane,.navitem,.select') as HTMLElement|null
   if(el){const b=el.getBoundingClientRect();el.style.setProperty('--x',(e.clientX-b.left)+'px');el.style.setProperty('--y',(e.clientY-b.top)+'px')}
 }
 function key(e:KeyboardEvent){
   if(dialog?.open)return
   if(e.ctrlKey&&e.key==='s'&&dirty){e.preventDefault();saveDraft()}
   if(e.altKey&&/^[1-7]$/.test(e.key)){e.preventDefault();go(+e.key-1)}
 }
 const general=[
  ['startup','Launch on Windows startup','Open DL when you sign in to Windows.'],
  ['tray','Minimize to tray','Hide DL in the notification area after launch or when minimized.'],
  ['close','Close after launching','Keep the Player open and exit DL. Disables session recording.'],
  ['remember','Remember last profile','Use the last selected profile instead of the default on startup.'],
  ['notifications','Notifications','Show in-app confirmations. Errors always appear.']
 ] as const
 const visual=[
  ['opaque','Reduce transparency','Use solid navigation and content surfaces.'],
  ['motion','Reduce motion','Disable transitions and pointer reflections.'],
  ['performance','Performance Mode','Remove decorative blur, motion and background layers.']
 ] as const
 const tabs=['General','Appearance','Roblox installation','Advanced']
</script>
<svelte:window onpointermove={shine} onkeydown={key}/>
<svelte:document onvisibilitychange={()=>hidden=document.hidden}/>
{#snippet button(text:string,icon:string,fn:()=>void,disabled=false,variant='')}
 <button class={'btn '+variant} onclick={fn} {disabled}><Icon name={icon} size={16}/>{text}</button>
{/snippet}
{#snippet mini(text:string,icon:string,fn:()=>void,disabled=false)}
 <button class="icon" title={text} aria-label={text} onclick={fn} {disabled}><Icon name={icon}/></button>
{/snippet}
{#snippet row(label:string,value:string)}
 <div class="line"><span>{label}</span><b title={value}>{value}</b></div>
{/snippet}
{#snippet toggle(label:string,detail:string,checked:boolean,change:(v:boolean)=>void,disabled=false)}
 <div class="setting"><div><strong>{label}</strong><p>{detail}</p></div><Switch {label} {checked} {change} {disabled}/></div>
{/snippet}
{#snippet profileSelector()}
 <Select label="Active profile" value={original?.name??'Default'} options={names} change={choose} disabled={busy}/>
{/snippet}
{#snippet actions()}
 {@render mini('Import JSON','Upload',()=>upload.click(),busy)}
 {@render mini('Export profile','Download',()=>command('export',{name:original?.name,flags:draft}),busy)}
 {@render mini('Preview raw JSON','CodeXml',()=>ask('Configuration preview',()=>{}))}
{/snippet}
{#snippet task()}
 {#if progress}
  <section class="task pane" role="status">
   <div class="flex items-center justify-between"><strong>{progress.phase}{progress.name?' · '+progress.name:''}</strong>
   {#if ['Installing','Downloading','Verifying files','Updating dedicated client','Checking for updates'].includes(progress.phase)}{@render button('Cancel','X',()=>rpc('cancel').catch(fail))}{/if}</div>
   {#if progress.total}
    <progress value={progress.done??0} max={progress.total}></progress>
    <div class="flex justify-between"><small>{bytes(progress.done??0)} / {bytes(progress.total)}</small>
    <small>{progress.speed?bytes(progress.speed)+'/s · '+Math.ceil((progress.total-(progress.done??0))/progress.speed)+'s remaining':''}{(progress.attempt??0)>1?' · Retry '+progress.attempt:''}</small></div>
   {/if}
  </section>
 {/if}
{/snippet}
{#snippet flagCard(g:Group,mode:number)}
 {@const index=choice(g,draft)}
 {@const why=reason(g)}
 {@const title=mode===3?optimization[g.key]:g.label}
 <article class="pane flag">
  <div class="flex items-center justify-between gap">
   <div class="min-w-0">
    <strong>{title}</strong>
    <span class:off={why} class="tag">{why?'Unsupported':index>=0?'Enabled':'Available'}</span>
    <p>{g.description}</p>
   </div>
   <div class="actions">
    {#if g.key!=='quality'&&g.options.length>1&&!why}
     <Select label={title+' value'} disabled={index<0} value={index<0?'Default':g.options[index].label} options={g.options.map(o=>o.label)} change={v=>set(g,g.options.findIndex(o=>o.label===v))}/>
    {/if}
    {#if mode!==3}{@render mini('Reset '+title,'RotateCcw',()=>set(g,-1),index<0)}{/if}
    <Switch label={title} checked={index>=0} disabled={!!why&&index<0} change={v=>set(g,v?(g.key==='quality'?10:g.key==='texture'?1:0):-1)}/>
   </div>
  </div>
 {#if g.key==='quality'&&!why&&index>=0}
  <div class="quality-slider">
   <span>1</span>
   <input type="range" min="1" max={g.options.length} step="1" value={index+1}
    aria-label="Quality level value" oninput={event=>set(g,event.currentTarget.valueAsNumber-1)}/>
   <span>{g.options.length}</span>
   <strong>Level {index+1}</strong>
  </div>
 {/if}
  {#if why}<p class="warn">{why}</p>{/if}
  {#if mode===1}<code>{g.ids.join(' · ')}</code>{/if}
  {#if mode===3}<p>{g.benefit} {g.cost}</p>{/if}
  <details><summary>Technical details</summary>
   <code>{g.ids.map(id=>id+' = '+(draft[id]??'Player default')).join('\n')}</code>
   <p>{g.benefit} {g.cost}</p>
   <p>Changes take effect on the next launch. Disabling this override returns control to Roblox.</p>
   <p>Reviewed {registry.date} · Roblox allowlist{g.src==='Roblox'?'':' and '+g.src}</p>
   <div class="actions">{@render button('Roblox source','ArrowUpRight',()=>command('source','Roblox'))}
   {#if g.src!=='Roblox'}{@render button(g.src,'ArrowUpRight',()=>command('source',g.src))}{/if}</div>
  </details>
 </article>
{/snippet}

<div id="shell" class:quiet class:solid={prefs?.opaque||prefs?.performance} class:lite={prefs?.performance} class:collapsed={prefs?.collapsed}
 data-theme={prefs?.theme??'Dark'} style:--accent={prefs?.accent??'#76e5c4'} style:--glass={(prefs?.intensity??68)/100} style:--blur={(prefs?.blur??16)+'px'}>
 <div class="sea"></div>
 <input hidden type="file" accept=".json,application/json" bind:this={upload} onchange={loadFile}/>
 <aside>
  <div class="brand"><div class="logo"></div><b>DL</b>{@render mini(prefs?.collapsed?'Expand sidebar':'Collapse sidebar','PanelLeft',()=>preference({collapsed:!prefs?.collapsed}))}</div>
  <nav aria-label="Main">
   {#each pages as label,i}
    <button class="navitem" aria-current={page===i?'page':undefined} aria-label={label} title={label+' · Alt+'+(i+1)} onclick={()=>go(i)}>
     <Icon name={icons[i]} size={19}/><span>{label}</span>
    </button>
   {/each}
  </nav>
  <footer><span>DL <span class="muted">v{snap?.version??'…'}</span></span><Icon name="Waves" size={18}/></footer>
 </aside>
 <div class="workspace">
  <header>
   <h1>{pages[page]}</h1>
   <button tabindex="-1" aria-label="Move window" class="drag" onmousedown={e=>{if(e.button===0)win(e.detail===2?'maximize':'drag')}}></button>
   <div class="controls">
    {@render mini('Minimize','Minus',()=>win(prefs?.tray?'tray':'minimize'))}
    {@render mini('Maximize or restore','Square',()=>win('maximize'))}
    {@render mini('Close','X',()=>win('quit'))}
   </div>
  </header>
  <main bind:this={main} class:home={page===0}>
   {#if !snap ||!prefs||!original}
    <div class="boot"><div class="logo"></div><p>{failure||'Opening DL…'}</p>{#if failure}{@render button('Retry','RefreshCw',start)}{/if}</div>
   {:else}
    {#if page!==0}<div class="intro"><p>{sub[page]}</p>{#if page<=3}<div class="actions">{@render profileSelector()}{@render actions()}</div>{/if}</div>{/if}
    {#if snap.running&&page!==0}<p class="note">The dedicated Player is running. Changes apply next launch.</p>{/if}
    {#if page===0}
     <section class="hero">
      <div class="hero-body">
       <div class="kicker"><i></i>MONAD STUDIOS EAST<i></i></div>
       <h2>Deepwoken</h2>
       <div class="ornament"><i></i><span>✦</span><i></i></div>
       <button class="launch" onclick={()=>command('launch')} disabled={busy||snap.running}>
        <Icon name={snap.running?'Activity':busy?'LoaderCircle':'Play'} solid={!busy&&!snap.running} size={20}/>
        {snap.running?'Player running':busy?'Working…':'Launch Deepwoken'}
       </button>
       {#if !snap.installed}<small>Installs the dedicated Player on first launch</small>
       {:else if snap.running}<small>Join status unavailable · Check the Player</small>{/if}
      </div>
     </section>
     {@render task()}
     <section class="summary pane">
      <div class="summary-item"><span class="tile"><Icon name="Layers" size={21}/></span><div><small>Active profile</small>{@render profileSelector()}</div></div>
      <button class="summary-item" onclick={()=>go(2)}><span class="tile"><Icon name="Monitor" size={21}/></span><div><small>Rendering API</small><strong>{api(draft)}</strong></div></button>
      <button class="summary-item" onclick={()=>go(3)}><span class="tile"><Icon name="Gauge" size={21}/></span><div><small>Optimizations</small><strong>{count(draft)} enabled</strong></div><Icon name="ChevronRight" size={17}/></button>
     </section>
     <div class="bottom">
      <section class="pane info">
       <div class="head"><h3><Icon name="Box" size={19}/>Dedicated client</h3>{@render mini('Check for Roblox updates','RefreshCw',()=>command('check'),busy)}</div>
       <div class="line"><span>Status</span><b class="status" class:ready={!!snap.installed&&snap.status==='Ready'}><i></i>{status}</b></div>
       {@render row('Installed version',snap.installed??'Not installed')}
       {@render row('Latest version',snap.latest??'Not checked')}
      </section>
      <section class="pane info">
       <div class="head"><h3><Icon name="Cpu" size={19}/>System</h3>{@render mini('View diagnostics','ArrowUpRight',()=>go(5))}</div>
       {@render row('GPU',snap.hardware.GPU)}
       {@render row('Available RAM',snap.hardware['Available RAM'])}
       {@render row('Refresh rate',snap.hardware['Refresh rate'])}
      </section>
     </div>
    {:else if page===1}
     <div class="tools">
      <label class="search"><Icon name="Search" size={17}/><input aria-label="Search flags" type="search" placeholder="Search flags" bind:value={q}/></label>
      <Select label="Category" value={category} options={['All categories',...categories]} change={v=>category=v}/>
      <Select label="Filter" value={filter} options={['All settings','Enabled','Supported','Unsupported','Modified']} change={v=>filter=v}/>
      {@render mini('Reset all overrides','RotateCcw',()=>ask('Reset all overrides?',()=>draft={}))}
     </div>
     {#each categories as c}
      {#if filtered.some(g=>g.category===c)}<h4>{c}</h4>
       {#each filtered.filter(g=>g.category===c) as g}{@render flagCard(g,1)}{/each}
      {/if}
     {/each}
     {#if !filtered.length}<p class="empty">No flags match these filters.</p>{/if}
    {:else if page===2}
     <div class="head"><h3>Rendering API</h3>{@render button('Restore Defaults','RotateCcw',()=>ask('Reset all overrides?',()=>draft={}))}</div>
     <p class="note">Requested · {api(draft)} &nbsp; / &nbsp; Detected · Unavailable</p>
     {#each renderers as r}
      {@const unavailable=r.group?reason(r.group):''}
      {@const disabled=r.status==='Unsupported'||!!unavailable}
      <button class="pane renderer" class:chosen={api(draft)===r.label} aria-pressed={api(draft)===r.label} {disabled} onclick={()=>draft=selectRenderer(draft,r.group)}>
       <span class="radio"></span><div><strong>{r.label}</strong><p>{unavailable||r.description}</p></div><span class="tag" class:off={disabled}>{disabled?'Unsupported':r.status}</span>
      </button>
     {/each}
     <h4>Image and display</h4>
     {#each groups.filter(g=>!['Rendering','Experimental'].includes(g.category)) as g}{@render flagCard(g,2)}{/each}
    {:else if page===3}
     <section class="pane advice"><h3><Icon name="Gauge"/>Workload and clarity</h3>
      <p>Compare the same route through a town, open water and a fight. Try a lower texture tier if memory is tight, or fewer samples if the GPU is busy. Keep effects and cover intact.</p>
      <small>Shared with Graphics · Restart the Player to apply</small></section>
     {#each groups.filter(g=>optimization[g.key]) as g}{@render flagCard(g,3)}{/each}
     <h4>Quality and distance</h4>
     {#each groups.filter(g=>['grass','geometry','quality'].includes(g.key)) as g}{@render flagCard(g,2)}{/each}
    {:else if page===4}
     <div class="head"><div class="actions">{@render button('New profile','Plus',()=>changeProfile('New profile'),false,'accent')}{@render button('Duplicate','Copy',()=>changeProfile('Duplicate profile'))}</div><div class="actions">{@render actions()}{@render mini('Restore built-in profiles','RotateCcw',()=>changeProfile('Restore built-in profiles?'))}</div></div>
     <div class="cards">
      {#each snap.library.profiles as p,i}
       <button class="pane profile" class:chosen={original.name===p.name} aria-pressed={original.name===p.name} onclick={()=>choose(p.name)}>
        <div class="head"><strong>{p.name}</strong><Icon name={original.name===p.name?'CircleCheck':'Layers'} size={17}/></div>
        <p>{desc[p.name]??'Personal configuration'}</p>
        <small>{count(p.flags)} enabled · {api(p.flags)}{i<7&&!equal(p.flags,snap.builtins[i].flags)?' · Edited':''}</small>
       </button>
      {/each}
     </div>
     {#if names.indexOf(original.name)>=7}
      <div class="actions">{@render button('Rename','Pencil',()=>changeProfile('Rename profile'))}{@render button('Delete','Trash2',()=>changeProfile('Delete profile?'),false,'danger')}</div>
     {/if}
     <div class="setting"><div><strong>Default launch profile</strong><p>{prefs.remember?'Remember last profile takes priority.':'Used on startup and by the desktop shortcut.'}</p></div><Select label="Default launch profile" value={snap.library.default} options={names} change={v=>saveLibrary({...snap!.library,default:v})}/></div>
     <section class="pane compare"><div class="head"><h3>Compare profiles</h3><div class="actions">{@render profileSelector()}<Icon name="ArrowLeftRight"/><Select label="Compare with" options={names} value={compare} change={v=>compare=v}/></div></div>
      {#each [...new Set([...Object.keys(draft),...Object.keys(right)])].filter(k=>right[k]!==draft[k]) as k}
       <div class="diff"><code>{k}</code><span>{draft[k]??'Default'}</span><span>{right[k]??'Default'}</span></div>
      {:else}<p>These configurations are identical.</p>{/each}
     </section>
    {:else if page===5}
     <Diagnostics {snap} {command} {preference} {busy}/>
    {:else}
     <div class="tabs">{#each tabs as t}<button class:chosen={section===t} onclick={()=>section=t}>{t}</button>{/each}</div>
     {@render task()}
     <section class="pane settings">
     {#if section==='General'}
      {#each general as item}{@render toggle(item[1],item[2],prefs[item[0]],v=>preference({[item[0]]:v}))}{/each}
      <div class="setting"><div><strong>DL updates</strong><p>{snap.appUpdates?'Check the project’s GitHub releases.':'This build has no published release feed.'}</p></div>{@render button('Check for updates','RefreshCw',()=>command('appUpdates'),!snap.appUpdates||busy)}</div>
     {:else if section==='Appearance'}
      <div class="setting"><strong>Theme</strong><Select label="Theme" value={prefs.theme} options={appearance} change={v=>preference({theme:v as Preferences['theme']})}/></div>
      <label class="setting"><strong>Accent color</strong><input type="color" value={prefs.accent} onchange={e=>preference({accent:e.currentTarget.value})}/></label>
      {#each ['intensity','blur'] as key}
       {@const k=key as 'intensity'|'blur'}
       <label class="setting"><strong>{k==='blur'?'Background blur':'Glass intensity'}</strong>
       <span class="actions"><input type="range" min="0" max={k==='blur'?30:100} disabled={prefs.opaque||prefs.performance} value={prefs[k]} onchange={e=>preference({[k]:+e.currentTarget.value})}/>{prefs[k]}{k==='blur'?'px':'%'}</span></label>
      {/each}
      {#each visual as item}{@render toggle(item[1],item[2],prefs[item[0]],v=>preference({[item[0]]:v}))}{/each}
     {:else if section==='Roblox installation'}
      <div class="setting stack"><strong>Dedicated Player location</strong><code>{snap.path}</code><p>Choose a parent folder before installing. DL creates its own DL-Roblox subfolder. Remove the dedicated client before moving it.</p>
      <div class="actions">{@render button('Choose folder','FolderOpen',()=>command('location',true),busy||!!snap.installed)}{#if snap.custom}{@render button('Use default','Undo2',()=>command('location',false),busy||!!snap.installed)}{/if}</div></div>
      {@render toggle('Automatic updates','Check installed builds on startup and update before launch.',prefs.autoUpdate,v=>preference({autoUpdate:v}))}
      <div class="setting stack"><strong>{status}</strong><p>Installed · {snap.installed??'Not installed'} &nbsp; / &nbsp; Latest · {snap.latest??'Not checked'}</p>
      <div class="actions wrap">{@render button('Check for updates','RefreshCw',()=>command('check'),busy)}
      {@render button(snap.status==='Installation failed'?'Retry':snap.installed?'Update':'Install Player','Download',()=>command('install'),busy||snap.running,'accent')}
      {@render button('Verify files','ShieldCheck',()=>command('verify'),busy||!snap.installed)}
      {@render button('Repair','RotateCcw',()=>command('repair'),busy||snap.running)}
      {@render button('Uninstall','Trash2',()=>ask('Uninstall dedicated Player?',()=>command('uninstall')),busy||snap.running||snap.status==='Not installed','danger')}</div></div>
      <p>DL keeps separate binaries and local overrides. Roblox may share sign-in, caches and in-game settings across installations.</p>
     {:else}
      <div class="setting"><div><strong>FastFlag compatibility</strong><p>Only removes support when an identifier disappears from the official list.</p></div>{@render button('Recheck','RefreshCw',()=>command('recheck'),busy)}</div>
      {#each ['Configuration','Installation','Logs','Exports'] as location}
       <div class="setting"><strong>{location} folder</strong>{@render button('Open','FolderOpen',()=>command('open',location),busy||location==='Installation'&&!snap.installed)}</div>
      {/each}
      <div class="setting"><strong>Deepwoken desktop shortcut</strong>{@render button('Create shortcut','ArrowUpRight',()=>command('shortcut'),busy)}</div>
      <div class="setting"><div><strong>Reset DL settings</strong><p>Keep profiles, installation and benchmarks.</p></div>{@render button('Reset settings','RotateCcw',()=>ask('Reset DL settings?',()=>command('reset')),busy,'danger')}</div>
     {/if}
     </section>
    {/if}
   {/if}
  </main>
  {#if dirty&&snap}
   <div class="savebar"><strong>Unsaved changes{original?.name==='Default'?' · Save to Custom':''}</strong><div class="actions">
    {@render button('Discard','Undo2',()=>draft={...original?.flags},busy)}
    {@render button('Save','Save',()=>saveDraft(),busy,'accent')}
   </div></div>
  {/if}
 </div>
 {#if message}<div role="status"><button class="toast" class:problem onclick={()=>message=''}><Icon name={problem?'TriangleAlert':'CircleCheck'}/>{message}<Icon name="X" size={15}/></button></div>{/if}
 <dialog bind:this={dialog} oncancel={()=>modal=''} aria-labelledby="modal-title">
  <form onsubmit={e=>{e.preventDefault();accept()}}>
   <h3 id="modal-title">{modal}</h3>
   {#if ['Import profile','Duplicate profile','New profile','Rename profile'].includes(modal)}
    <label>Profile name<input required maxlength="40" type="text" bind:value={input}/></label>
   {:else if modal==='Configuration preview'}<pre>{JSON.stringify(draft,null,2)}</pre><p>ClientSettings / ClientAppSettings.json</p>
   {:else if modal==='Uninstall dedicated Player?'}<p>Remove the managed Player files under {snap?.path}. Your profiles and standard Roblox installation stay in place.</p>
   {:else if modal==='Replace Custom?'}<p>Default is protected. Saving will replace your existing Custom overrides.</p>
   {:else if modal==='Save before launching'}<p>Save the current overrides and launch the dedicated Player.</p>
   {:else}<p>Confirm this change for DL. {modal==='Reset all overrides?'?'You can discard the changes before saving.':'This action cannot be undone.'}</p>{/if}
   <div class="actions">{#if modal!=='Configuration preview'}<button class="btn" type="button" onclick={()=>dialog.close()}>Cancel</button>{/if}<button class="btn accent" type="submit">{modal==='Configuration preview'?'Done':'Confirm'}</button></div>
  </form>
 </dialog>
</div>
