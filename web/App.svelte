<script lang="ts">
 import {onMount,tick} from 'svelte'
 import {rpc,subscribe,api,active,allowlisted,bytes,choice,count,desc,equal,groups,lines,notes,parseFlags,readShareCode,shareCode,registry,renderers,selectRenderer,update,problem as flagProblem,type Group,type Snapshot,type Library,type Profile,type Flags,type Progress,type Preferences} from './model'
 import {settled} from './notebook'
 import Icon from './Icon.svelte'
 import Select from './Select.svelte'
 import Switch from './Switch.svelte'
 import Diagnostics from './Diagnostics.svelte'
 import Modules from './Modules.svelte'
 const pages=['Home','FastFlags','Graphics','Optimization','Profiles','Diagnostics','Settings',"What's new",'Modules']
 /** Sidebar order. Page numbers stay fixed. */
 const order=[0,1,2,3,4,8,5,6,7]
 const icons=['House','Flag','Monitor','Gauge','Layers','Activity','Settings','Sparkles','Puzzle']
 const sub=['','Review allowlisted settings, edit raw FastFlags and preview the exact JSON.','Choose a renderer preference and adjust image quality.','Tune visual workload while preserving gameplay cues.','Choose what DL applies to the dedicated Player.','Inspect this PC and compare recorded sessions.','Make DL work the way you play.','Changes in each DL release.','Optional tools inside DL.']
 const categories=[...new Set(groups.filter(g=>!g.risk).map(g=>g.category))]
 const riskGroups=groups.filter(g=>g.risk)
 const flagTabs=['Reviewed','Use at your own risk','Editor']
 const presets:{label:string,icon:string,detail:string,flags:Flags}[]=[
  {label:'No fog',icon:'Haze',detail:'Gray sky with the paused voxelizer, the combination commonly used to remove fog and atmosphere. Lighting can stay stale after moving between areas.',flags:{FFlagDebugSkyGray:'True',DFFlagDebugPauseVoxelizer:'True'}},
  {label:'No grass',icon:'Layers',detail:'Set the near and far grass distances to 0. Removes rendered terrain grass and the cover it gives.',flags:{FIntFRMMinGrassDistance:'0',FIntFRMMaxGrassDistance:'0'}},
  {label:'Still grass',icon:'Waves',detail:'Set the grass motion factor to 0 so animated grass stops moving.',flags:{FIntGrassMovementReducedMotionFactor:'0'}},
  {label:'Lowest geometry detail',icon:'Box',detail:'Switch solid geometry to its lowest detail tier at every distance. Buildings and props can look simplified.',flags:{DFIntCSGLevelOfDetailSwitchingDistance:'0',DFIntCSGLevelOfDetailSwitchingDistanceL12:'0',DFIntCSGLevelOfDetailSwitchingDistanceL23:'0',DFIntCSGLevelOfDetailSwitchingDistanceL34:'0'}},
  {label:'Clean view',icon:'Image',detail:'No fog plus still grass. Keeps grass cover but removes fog and grass motion.',flags:{FFlagDebugSkyGray:'True',DFFlagDebugPauseVoxelizer:'True',FIntGrassMovementReducedMotionFactor:'0'}},
  {label:'Short grass',icon:'Layers',detail:'Draw grass only near the camera (0 to 60 studs). Keeps nearby cover and drops distant grass.',flags:{FIntFRMMinGrassDistance:'0',FIntFRMMaxGrassDistance:'60'}},
  {label:'Reduced geometry distance',icon:'Box',detail:'Switch solid geometry to lower detail sooner (100, 200, 300 and 400 studs). Less aggressive than Lowest geometry detail.',flags:{DFIntCSGLevelOfDetailSwitchingDistance:'100',DFIntCSGLevelOfDetailSwitchingDistanceL12:'200',DFIntCSGLevelOfDetailSwitchingDistanceL23:'300',DFIntCSGLevelOfDetailSwitchingDistanceL34:'400'}},
  {label:'Potato mode',icon:'Gauge',detail:'Everything at its lowest: no fog, no grass, still grass, lowest geometry detail, quality level 1, low textures and no MSAA. The game will look very plain.',flags:{FFlagDebugSkyGray:'True',DFFlagDebugPauseVoxelizer:'True',FIntFRMMinGrassDistance:'0',FIntFRMMaxGrassDistance:'0',FIntGrassMovementReducedMotionFactor:'0',DFIntCSGLevelOfDetailSwitchingDistance:'0',DFIntCSGLevelOfDetailSwitchingDistanceL12:'0',DFIntCSGLevelOfDetailSwitchingDistanceL23:'0',DFIntCSGLevelOfDetailSwitchingDistanceL34:'0',DFIntDebugFRMQualityLevelOverride:'1',DFFlagTextureQualityOverrideEnabled:'True',DFIntTextureQualityOverride:'0',FIntDebugForceMSAASamples:'1'}}
 ]
 const appearance=['Dark','Light','System']
 const optimization:Record<string,string>={texture:'Reduce texture workload',msaa:'Reduce edge sampling',dpi:'Render at native resolution',fullscreen:'Alternate fullscreen behavior'}
 let page=$state(0),snap=$state<Snapshot>(),failure=$state(''),message=$state(''),problem=$state(false),busy=$state(false),progress=$state<Progress>(),hidden=$state(false)
 let regions=$state<string[]>([]),regionError=$state(''),wiki=$state(0),tool=$state(''),cache=$state<{bytes:number,items:number}>(),q=$state(''),flagTab=$state('Reviewed'),editorQ=$state(''),input2=$state(''),category=$state('All categories'),filter=$state('All settings'),section=$state('General'),compare=$state('Balanced')
 let draft=$state<Flags>({}),modal=$state(''),input=$state(''),dialog:HTMLDialogElement,upload:HTMLInputElement,flagUpload:HTMLInputElement,main:HTMLElement,after:()=>void=()=>{}
 let right=$derived(snap?.library.profiles.find(p=>p.name===compare)?.flags??{})
 let original=$derived(snap?.library.profiles.find(p=>p.name===snap?.library.active))
 let names=$derived(snap?.library.profiles.map(p=>p.name)??[])
 let prefs=$derived(snap?.settings)
 let linux=$derived(snap?.platform==='linux')
 let status=$derived(progress?.phase||(snap?.running?'Dedicated Player running':snap?.status??'Not installed'))
 let dirty=$derived(!equal(draft,original?.flags??{}))
 let quiet=$derived(prefs?.performance||prefs?.motion||hidden||snap?.running)
 let entries=$derived(Object.entries(draft).filter(([k,v])=>(k+' '+v).toLowerCase().includes(editorQ.trim().toLowerCase())).sort(([a],[b])=>a.localeCompare(b)))
 let filtered=$derived(groups.filter(g=>!g.risk&&[g.category,g.label,g.description,...g.ids].join(' ').toLowerCase().includes(q.trim().toLowerCase())&&(category==='All categories'||category===g.category)&&(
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
   if(action==='quit'&&dirty){ask('Discard unsaved changes?',()=>void settled().then(()=>rpc('window','quit')).catch(fail));return}
   if(action==='quit'){void settled().then(()=>rpc('window',action)).catch(fail);return}
   void rpc('window',action).catch(fail)
 }
 async function command(method:string,payload:unknown=null):Promise<string|undefined>{
   let done:string|undefined
   if(busy)return
   if(method==='launch'&&dirty){ask('Save before launching',()=>saveDraft(true));return}
   busy=true
   try{
    await saving
    const result=await rpc<string>(method,payload)
    progress=undefined
    await refresh()
    if(result)tell(result)
    done=result
    if((method==='launch'||method==='launchAs')&&snap?.running){
     if(prefs?.close)win('quit')
     else if(prefs?.tray)win('tray')
    }
   }catch(e){progress=undefined;fail(e);await refresh().catch(()=>{})}
   finally{busy=false}
   return done
 }
 /** Startup check for a newer DL release. Quiet unless an update exists. */
 async function checkDL(){
  try{
   await rpc('appUpdate','Check')
   const next=await rpc<Snapshot>('snapshot')
   if(snap)snap.appUpdate=next.appUpdate
   if(next.appUpdate)tell(`DL ${next.appUpdate} is available · Settings → General`)
  }catch{/* Offline or GitHub unavailable: try again next start */}
 }
 async function updateDL(){
  if((await command('appUpdate','Install'))?.includes('DL will'))win('quit')
 }
 async function start(){
  try{
   failure=''
   await subscribe(receive)
   await refresh(true)
   if(snap?.warning)tell(snap.warning,true)
   if(prefs?.dlUpdates)void checkDL()
   const direct=await rpc<boolean>('direct')
   if(!direct)welcome()
   if(direct)await command('launch')
   else if(snap?.installed&&prefs?.autoUpdate&&!snap.running)await command('auto')
  }catch(e){failure=String(e)}
 }
 function receive(v:Progress){
    if(v.phase==='hidden'||v.phase==='visible'){hidden=v.phase==='hidden';return}
    if(v.wiki){if(!dialog?.open){if(page!==8)go(8);wiki++}return}
    if(v.ended){progress=undefined;refresh().catch(fail);if(v.error)fail(v.error);else tell('Dedicated Player closed');return}
    if(v.error){fail(v.error);return}
    if(v.auto){if(busy||snap?.running||dialog.open)tell('Finish the current task before launching.',true);else void command('launch');return}
    if(busy)progress=v
 }
 onMount(()=>{void start()})
 function reason(g:Group){return g.reason||(linux&&g.key==='dx'?'Direct3D is not available on Linux. The preference stays in the profile for Windows.':'')||(g.ids.some(id=>snap?.blocked.includes(id))?'Missing from the last successful allowlist check.':'')}
 function set(g:Group,n:number){if(n<0||!reason(g))draft=update(g,draft,n)}
 function setFlag(id:string,value:string){const next={...draft};if(value==='')delete next[id];else next[id]=value.trim();draft=next}
 function removeFlags(ids:string[]){const next={...draft};for(const id of ids)delete next[id];draft=next}
 function toggleRisk(g:Group,on:boolean){
  if(!on){removeFlags(g.ids);return}
  if(reason(g))return
  if(g.range){const next={...draft};for(const id of g.ids)next[id]??=String(g.range[0]);draft=next}else draft=update(g,draft,0)
 }
 const presetOn=(f:Flags)=>Object.entries(f).every(([k,v])=>draft[k]===v)
 function togglePreset(f:Flags,on:boolean){
  if(!on){removeFlags(Object.keys(f));return}
  if(Object.keys(f).some(id=>riskGroups.some(g=>g.ids.includes(id)&&reason(g)))){tell('A flag in this preset is missing from the last allowlist check.',true);return}
  draft={...draft,...f}
 }
 function mergeFlags(text:string){
  try{
   const r=parseFlags(text),n=Object.keys(r.flags).length
   if(!n&&!r.skipped.length&&!r.invalid.length)throw Error('No FastFlags found. Paste a JSON object or lines such as Name=Value.')
   let next={...draft}
   if(Object.keys(r.flags).some(k=>k.startsWith('FFlagDebugGraphicsPrefer')))next=selectRenderer(next)
   draft={...next,...r.flags}
   const parts=[`Imported ${n} FastFlag${n===1?'':'s'}`]
   if(r.skipped.length)parts.push(`skipped ${r.skipped.length} not on the Roblox allowlist`)
   if(r.invalid.length)parts.push(`${r.invalid.length} unreadable`)
   tell(parts.join(' · '),!n)
  }catch(e){fail(e)}
 }
 async function loadFlags(){
  const file=flagUpload.files?.[0];flagUpload.value=''
  if(!file)return
  if(file.size>65536){tell('FastFlag file exceeds 64 KiB',true);return}
  mergeFlags(await file.text())
 }
 function copy(text:string,what:string){navigator.clipboard.writeText(text).then(()=>tell('Copied '+what)).catch(fail)}
 function addFlag(){
  const name=input.trim()
  if(!allowlisted.has(name)){tell(name+' is not on the Roblox allowlist. Roblox ignores it, so DL does not write it.',true);return}
  mergeFlags(JSON.stringify({[name]:input2}))
 }
 function go(n:number){page=n;main?.scrollTo({top:0});if(n===5)refresh().catch(fail);if(n===6&&section==='Roblox installation')void measure();if(n===6&&section==='General')void loadRegions()}
 function openSection(t:string){section=t;if(t==='Roblox installation')void measure();if(t==='General')void loadRegions()}
 async function measure(){try{cache=await rpc('cache','Measure')}catch{cache=undefined}}
 async function cleanCache(){await command('cache','Clear');await measure()}
 async function importSettings(){if(await command('backup','Import'))await refresh(true)}
 /** After an update, open What's new once for the running version. */
 function welcome(){
  if(!snap||!prefs||prefs.seen===snap.version)return
  const first=prefs.seen===''
  preference({seen:snap.version})
  if(!first&&notes.some(n=>n.version===snap!.version))go(7)
 }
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
 async function importCode(code:string){
  try{
   const p=await rpc<Profile>('import',readShareCode(code))
   ask('Import profile',()=>add(input.trim(),p.flags),names.includes(p.name)?p.name+' copy':p.name)
  }catch(e){fail(e)}
 }
 /** Region names come from the network once per run, only while matchmaking is on. */
 async function loadRegions(){
  if(regions.length||!prefs?.matchmaking)return
  regionError=''
  try{await saving;regions=await rpc<string[]>('regions')}catch(e){regionError=e instanceof Error?e.message:String(e)}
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
   if(e.altKey&&/^[1-9]$/.test(e.key)){e.preventDefault();go(order[+e.key-1])}
 }
 const general=$derived([
  ['startup',linux?'Launch at login':'Launch on Windows startup',linux?'Open DL when you sign in to your desktop.':'Open DL when you sign in to Windows.'],
  ['tray','Minimize to tray',linux?'Hide DL in the tray after launch or when minimized. Some desktops, such as GNOME, need a tray extension. Opening DL again always brings it back.':'Hide DL in the notification area after launch or when minimized.'],
  ['close','Close after launching','Keep the Player open and exit DL. Disables session recording.'],
  ['remember','Remember last profile','Use the last selected profile instead of the default on startup.'],
  ['notifications','Notifications','Show in-app confirmations. Errors always appear.']
 ] as const)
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
   {#if ['Installing','Downloading','Verifying files','Updating dedicated client','Checking for updates','Downloading DL update'].includes(progress.phase)||progress.phase.startsWith('Searching for ')}{@render button('Cancel','X',()=>rpc('cancel').catch(fail))}{/if}</div>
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

{#snippet riskCard(g:Group)}
 {@const on=active(g,draft)}
 {@const why=reason(g)}
 <article class="pane flag">
  <div class="flex items-center justify-between gap">
   <div class="min-w-0"><strong>{g.label}</strong><span class="tag off">{why?'Unsupported':on?'Enabled':'At your own risk'}</span><p>{g.description}</p></div>
   <div class="actions">
    {@render mini('Reset '+g.label,'RotateCcw',()=>removeFlags(g.ids),!on)}
    <Switch label={g.label} checked={on} disabled={!!why&&!on} change={v=>toggleRisk(g,v)}/>
   </div>
  </div>
  {#if g.range&&on}
   <div class="numbers">
    {#each g.ids as id}
     {@const issue=id in draft?flagProblem(id,draft):''}
     <label><code>{id}</code><input type="number" min={g.range[0]} max={g.range[1]} step="1" placeholder="Player default" aria-label={id} value={draft[id]??''} onchange={e=>setFlag(id,e.currentTarget.value)}/>{#if issue}<small class="warn">{issue}</small>{/if}</label>
    {/each}
   </div>
   <small>Whole numbers from {g.range[0]} through {g.range[1]}. Leave a field empty to keep the Player default for it.</small>
  {/if}
  {#if why}<p class="warn">{why}</p>{/if}
  <p>{g.benefit} {g.cost}</p>
  {#if !g.range}<code>{g.ids.map(id=>id+' = '+(draft[id]??'Player default')).join('\n')}</code>{/if}
 </article>
{/snippet}

<div id="shell" class:quiet class:solid={prefs?.opaque||prefs?.performance} class:lite={prefs?.performance} class:collapsed={prefs?.collapsed}
 data-theme={prefs?.theme??'Dark'} style:--accent={prefs?.accent??'#e0907a'} style:--glass={(prefs?.intensity??68)/100} style:--blur={(prefs?.blur??16)+'px'}>
 <div class="sea"></div>
 <input hidden type="file" accept=".json,application/json" bind:this={upload} onchange={loadFile}/>
 <input hidden type="file" accept=".json,.txt,application/json,text/plain" bind:this={flagUpload} onchange={loadFlags}/>
 <aside>
  <div class="brand"><div class="logo"></div><b>DL</b>{@render mini(prefs?.collapsed?'Expand sidebar':'Collapse sidebar','PanelLeft',()=>preference({collapsed:!prefs?.collapsed}))}</div>
  <nav aria-label="Main">
   {#each order as i,n}
    {@const label=pages[i]}
    <button class="navitem" aria-current={page===i?'page':undefined} aria-label={label} title={label+' · Alt+'+(n+1)} onclick={()=>{if(i===8){wiki=0;tool=''};go(i)}}>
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
       <div class="launch-with"><Select label="Launch with another profile" value="Launch with…" options={names.filter(n=>n!==original.name)} change={v=>command('launchAs',v)} disabled={busy||snap.running}/></div>
       {#if !snap.installed}<small>{linux?'Installs a private copy of Sober on first launch':'Installs the dedicated Player on first launch'}</small>
       {:else if snap.running}<small>Join status unavailable · Check the Player</small>
       {:else if (prefs.deepbind&&snap.deepbind)||snap.programs.some(p=>p.enabled)}<small>Opens with Deepwoken · {[...(prefs.deepbind&&snap.deepbind?['Deepbind']:[]),...snap.programs.filter(p=>p.enabled).map(p=>p.name)].join(', ')}</small>{/if}
      </div>
      <small class="credit">Art · SudoMesh · Official Deepwoken thumbnail</small>
     </section>
     {#if snap.appUpdate}<button class="pane renderer" onclick={()=>{section='General';go(6)}}><Icon name="CloudDownload"/><div><strong>DL {snap.appUpdate} is available</strong><p>Open Settings → General to install it.</p></div><Icon name="ChevronRight" size={17}/></button>{/if}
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
       {@render row(linux?'Installed Sober':'Installed version',snap.installed??'Not installed')}
       {@render row(linux?'Latest Sober':'Latest version',snap.latest??'Not checked')}
      </section>
      <section class="pane info">
       <div class="head"><h3><Icon name="Cpu" size={19}/>System</h3>{@render mini('View diagnostics','ArrowUpRight',()=>go(5))}</div>
       {@render row('GPU',snap.hardware.GPU)}
       {@render row('Available RAM',snap.hardware['Available RAM'])}
       {@render row('Refresh rate',snap.hardware['Refresh rate'])}
      </section>
     </div>
    {:else if page===1}
     <div class="tabs">{#each flagTabs as t}<button class:chosen={flagTab===t} onclick={()=>flagTab=t}>{#if t!=='Reviewed'}<Icon name={t==='Editor'?'CodeXml':'TriangleAlert'} size={15}/>{/if}{t}</button>{/each}</div>
     {#if flagTab==='Reviewed'}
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
     {:else if flagTab==='Use at your own risk'}
      <section class="pane risk"><h3><Icon name="TriangleAlert"/>Use at your own risk</h3>
       <p>These flags are on the Roblox local allowlist, but they change what you see: fog, sky, grass, distant geometry and lighting updates. DL has not verified their effect in Deepwoken, and no performance gain is guaranteed. Roblox can ignore them or remove them from the allowlist at any time. They can hide visual cues, so check the result before relying on it in combat.</p>
       <small>Changes apply on the next launch · Turn a preset off to return control to Roblox</small></section>
      <h4>Presets</h4>
      {#each presets as p}
       {@const on=presetOn(p.flags)}
       <article class="pane flag"><div class="flex items-center justify-between gap">
        <div class="min-w-0"><strong>{p.label}</strong><span class="tag off">At your own risk</span><p>{p.detail}</p></div>
        <div class="actions"><Switch label={p.label} checked={on} change={v=>togglePreset(p.flags,v)}/></div></div>
        <code>{Object.entries(p.flags).map(([k,v])=>k+' = '+v).join('\n')}</code>
       </article>
      {/each}
      <h4>Individual flags</h4>
      {#each riskGroups as g}{@render riskCard(g)}{/each}
     {:else}
      <div class="tools">
       <label class="search"><Icon name="Search" size={17}/><input aria-label="Search FastFlags" type="search" placeholder="Search FastFlags" bind:value={editorQ}/></label>
       {@render button('Add','Plus',()=>{input2='';ask('Add FastFlag',addFlag)},false,'accent')}
       {@render button('Paste','FileJson',()=>ask('Import FastFlags',()=>mergeFlags(input)))}
       {@render mini('Import JSON file','Upload',()=>flagUpload.click())}
       {@render mini('Export JSON file','Download',()=>command('exportFlags',draft),busy)}
       {@render mini('Copy as JSON','Copy',()=>copy(JSON.stringify(draft,null,2),'JSON'))}
       {@render mini('Copy as lines','FileText',()=>copy(lines(draft),'lines'))}
       {@render mini('Delete all FastFlags','Trash2',()=>ask('Reset all overrides?',()=>draft={}),!Object.keys(draft).length)}
      </div>
      <section class="pane editor" aria-label="FastFlag editor">
       <div class="erow ehead"><span>Name</span><span>Value</span><span></span></div>
       {#each entries as [id,value] (id)}
        {@const issue=flagProblem(id,draft)}
        <div class="erow" class:bad={issue}>
         <code title={id}>{id}</code>
         <input type="text" aria-label={id+' value'} spellcheck="false" {value} onchange={e=>setFlag(id,e.currentTarget.value)}/>
         {@render mini('Delete '+id,'Trash2',()=>removeFlags([id]))}
         {#if issue}<small class="warn">{issue}</small>{/if}
        </div>
       {:else}<p class="empty">{Object.keys(draft).length?'No FastFlags match this search.':'No FastFlags in this profile. Add one, paste lines or import a JSON file.'}</p>{/each}
      </section>
      <p class="note">Editing {original.name}. Paste JSON objects or single lines such as <b>Name=Value</b> or <b>"Name": "Value"</b>. Booleans and numbers are converted to strings. Flags outside the Roblox allowlist are skipped because Roblox ignores them. Save to apply on the next launch.</p>
     {/if}
    {:else if page===2}
     <div class="head"><h3>Rendering API</h3>{@render button('Restore Defaults','RotateCcw',()=>ask('Reset all overrides?',()=>draft={}))}</div>
     <p class="note">Requested · {api(draft)} &nbsp; / &nbsp; Detected · Unavailable</p>
     {#each renderers.filter(r=>!linux||!r.label.startsWith('DirectX')) as r}
      {@const unavailable=r.group?reason(r.group):''}
      {@const disabled=r.status==='Unsupported'||!!unavailable}
      <button class="pane renderer" class:chosen={api(draft)===r.label} aria-pressed={api(draft)===r.label} {disabled} onclick={()=>draft=selectRenderer(draft,r.group)}>
       <span class="radio"></span><div><strong>{r.label}</strong><p>{unavailable||r.description}</p></div><span class="tag" class:off={disabled}>{disabled?'Unsupported':r.status}</span>
      </button>
     {/each}
     <h4>Image and display</h4>
     {#each groups.filter(g=>g.category!=='Rendering'&&!g.risk) as g}{@render flagCard(g,2)}{/each}
    {:else if page===3}
     <section class="pane advice"><h3><Icon name="Gauge"/>Workload and clarity</h3>
      <p>Compare the same route through a town, open water and a fight. Try a lower texture tier if memory is tight, or fewer samples if the GPU is busy. Keep effects and cover intact.</p>
      <small>Shared with Graphics · Restart the Player to apply</small></section>
     {#each groups.filter(g=>optimization[g.key]) as g}{@render flagCard(g,3)}{/each}
     <h4>Quality and distance</h4>
     {#each groups.filter(g=>g.key==='quality') as g}{@render flagCard(g,2)}{/each}
     <button class="pane renderer" onclick={()=>{flagTab='Use at your own risk';go(1)}}><Icon name="Haze"/><div><strong>No fog, grass and geometry distance</strong><p>{count(Object.fromEntries(Object.entries(draft).filter(([k])=>riskGroups.some(g=>g.ids.includes(k)))))} enabled · Open in FastFlags → Use at your own risk</p></div><Icon name="ChevronRight" size={17}/></button>
    {:else if page===4}
     <div class="head"><div class="actions">{@render button('New profile','Plus',()=>changeProfile('New profile'),false,'accent')}{@render button('Duplicate','Copy',()=>changeProfile('Duplicate profile'))}{@render button('Copy share code','Share2',()=>copy(shareCode({name:original!.name,flags:draft}),'share code for '+original!.name))}{@render button('Import code','ClipboardPaste',()=>ask('Import profile code',()=>void importCode(input)))}</div><div class="actions">{@render actions()}{@render mini('Restore built-in profiles','RotateCcw',()=>changeProfile('Restore built-in profiles?'))}</div></div>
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
    {:else if page===8}
     <Modules {snap} {preference} {busy} open={wiki} {tool} use={t=>{tool=t;main?.scrollTo({top:0})}} {tell} {ask} close={()=>wiki=0} show={()=>wiki++}/>
    {:else if page===7}
     {#each notes as note,i}
      <section class="pane notes">
       <div class="noteshead"><h2>DL {note.version}</h2>{#if note.version===snap.version}<span class="tag">Installed</span>{:else if i===0}<span class="tag">Latest</span>{/if}</div>
       {#each note.blocks as block}
        <svelte:element this={block.kind==='heading'?'h3':block.kind==='item'?'li':'p'}>{#each block.parts as part}{#if part.code}<code>{part.text}</code>{:else if part.strong}<b>{part.text}</b>{:else}{part.text}{/if}{/each}</svelte:element>
       {/each}
      </section>
     {:else}<p class="note">No release notes in this build.</p>{/each}
    {:else if page===5}
     <Diagnostics {snap} {command} {preference} {busy}/>
    {:else if page===6}
     <div class="tabs">{#each tabs as t}<button class:chosen={section===t} onclick={()=>openSection(t)}>{t}</button>{/each}</div>
     {@render task()}
     <section class="pane settings">
     {#if section==='General'}
      {#each general as item}{@render toggle(item[1],item[2],prefs[item[0]],v=>preference({[item[0]]:v}))}{/each}
      {@render toggle('Better matchmaking','Not working for Deepwoken yet: RoValra has no region data for its servers, so Roblox still chooses. Let DL choose the server you join, prioritizing the shortest distance to you. Uses the public Roblox server list, RoValra for server regions and, on Auto, ipinfo.io for your approximate location. No account data is sent.',prefs.matchmaking,v=>{preference({matchmaking:v});void loadRegions()})}
      {#if prefs.matchmaking}
       <div class="setting"><div><strong>Preferred region</strong><p>{regionError||'Choose a region, or leave Auto for the nearest one. If it has no open server, DL uses the closest region that has one. Deepwoken can still move you to another server after the menu.'}</p></div>
        <span class="actions">{#if regionError}{@render button('Retry','RefreshCw',loadRegions)}{/if}<Select label="Preferred region" value={prefs.region} options={[...new Set(['Auto',prefs.region,...regions])]} change={v=>preference({region:v})}/></span></div>
      {/if}
      {#if !linux}
      {@render toggle('Open Deepbind with Deepwoken',snap.deepbind?'Start Deepbind after the dedicated Player launches. Skipped if it is already running.':'Find or choose the Deepbind program below first.',prefs.deepbind,v=>preference({deepbind:v}),!snap.deepbind)}
      <div class="setting stack"><strong>Deepbind program</strong><code>{snap.deepbind??'Not set'}</code>
       <div class="actions wrap">{@render button('Find Deepbind','Search',()=>command('companion','Detect'),busy)}{@render button('Choose file','FolderOpen',()=>command('companion','Choose'),busy)}{#if snap.deepbind}{@render button('Remove','X',()=>command('companion','Clear'),busy)}{/if}</div></div>
      {/if}
      <div class="setting stack"><strong>Other programs to open with Deepwoken</strong><p>Add programs such as Discord or OBS. They start after the Player, unless already running. Roblox Player files cannot be added. Up to 8.</p>
       {#each snap.programs as prog,i}
        <div class="program"><Switch label={'Open '+prog.name+' with Deepwoken'} checked={prog.enabled} change={v=>command('program',{enable:[i,v]})} disabled={busy}/><div class="min-w-0"><b>{prog.name}</b><code title={prog.path}>{prog.path}</code></div>{@render mini('Remove '+prog.name,'Trash2',()=>command('program',{remove:i}),busy)}</div>
       {/each}
       <div class="actions">{@render button('Add program','Plus',()=>command('program','add'),busy||snap.programs.length>=8)}</div></div>
      <div class="setting stack"><strong>DL updates</strong><p>{snap.appUpdate?`DL ${snap.appUpdate} is available. You have ${snap.version}.`:`DL ${snap.version}. Checks the project’s GitHub releases.`} {linux?(snap.selfUpdate?'The download is verified against the release checksums. The AppImage replaces itself and restarts.':'This copy came from a package, so DL opens the release page for the new one.'):'The download is verified against the release checksums. The installed version runs the new installer. The portable DL.exe replaces itself and restarts.'}</p>
       <div class="actions wrap">{@render button('Check for updates','RefreshCw',()=>command('appUpdate','Check'),busy)}{#if snap.appUpdate}{@render button((linux&&!snap.selfUpdate?'Get DL ':'Install DL ')+snap.appUpdate,'Download',()=>linux&&!snap!.selfUpdate?void updateDL():ask('Update DL?',updateDL),busy||snap.running,'accent')}{/if}</div></div>
      {@render toggle('Check for DL updates on startup','Ask GitHub for the latest DL release each time DL opens. Nothing is installed without your confirmation.',prefs.dlUpdates,v=>preference({dlUpdates:v}))}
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
      {#if !linux}<div class="setting"><div><strong>Clean cache</strong><p>{cache?cache.items?`${bytes(cache.bytes)} in ${cache.items} item${cache.items===1?'':'s'}: downloaded Player packages, DL installers and older or unfinished Player builds.`:'Nothing to clean.':'Downloaded Player packages, DL installers and older or unfinished Player builds.'} The current build, your profiles and the standard Roblox folders are kept.</p></div>{@render button('Clean cache','Eraser',()=>ask('Clean cache?',cleanCache),busy||snap.running||!cache?.items)}</div>{/if}
      <p>{linux?'Roblox has no Linux Player. DL runs Sober, a closed-source community app that Roblox does not support, from Flathub. This private copy has its own files, settings and sign-in, separate from any Sober you already use. Sober downloads Roblox itself and keeps it up to date.':'DL keeps separate binaries and local overrides. Roblox may share sign-in, caches and in-game settings across installations.'}</p>
     {:else}
      <div class="setting"><div><strong>FastFlag compatibility</strong><p>Only removes support when an identifier disappears from the official list.</p></div>{@render button('Recheck','RefreshCw',()=>command('recheck'),busy)}</div>
      {#each ['Configuration','Installation','Logs','Exports'] as location}
       <div class="setting"><strong>{location} folder</strong>{@render button('Open','FolderOpen',()=>command('open',location),busy||location==='Installation'&&!snap.installed)}</div>
      {/each}
      <div class="setting"><div><strong>DL settings backup</strong><p>Profiles, preferences, builds{linux?'':', Deepbind'} and other programs in one file, for another PC or a reinstall. The Player location stays with each PC.</p></div><div class="actions">{@render button('Export','Upload',()=>command('backup','Export'),busy)}{@render button('Import','Download',()=>ask('Import DL settings?',importSettings),busy||dirty)}</div></div>
      <div class="setting"><strong>{linux?'Deepwoken in the applications menu':'Deepwoken desktop shortcut'}</strong>{@render button('Create shortcut','ArrowUpRight',()=>command('shortcut'),busy)}</div>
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
   {:else if modal==='Add FastFlag'}
    <label>Name<input required list="allowlisted" type="text" spellcheck="false" bind:value={input}/></label>
    <datalist id="allowlisted">{#each [...allowlisted].filter(id=>!(id in draft)) as id}<option value={id}></option>{/each}</datalist>
    <label>Value<input required type="text" spellcheck="false" bind:value={input2}/></label>
    <p>Only flags on the Roblox allowlist are accepted.</p>
   {:else if modal==='Import profile code'}
    <label>Profile code<textarea required rows="5" spellcheck="false" placeholder="DL1-…" bind:value={input}></textarea></label>
    <p>Paste a code from Copy share code. DL checks every flag before adding the profile.</p>
   {:else if modal==='Import FastFlags'}
    <label>JSON or single lines<textarea required rows="9" spellcheck="false" placeholder={'{"FFlagDebugSkyGray": "True"}\nDFFlagDebugPauseVoxelizer=True'} bind:value={input}></textarea></label>
    <p>Imported flags are added to the current draft. Existing values with the same name are replaced.</p>
   {:else if modal==='Configuration preview'}<pre>{JSON.stringify(draft,null,2)}</pre><p>{linux?'Sober config.json · fflags':'ClientSettings / ClientAppSettings.json'}</p>
   {:else if modal==='Uninstall dedicated Player?'}<p>{linux?`Remove the private Sober under ${snap?.path}, including its sign-in and settings. You sign in again after the next install. Your profiles and your own Sober stay in place.`:`Remove the managed Player files under ${snap?.path}. Your profiles and standard Roblox installation stay in place.`}</p>
   {:else if modal==='Update DL?'}<p>DL downloads version {snap?.appUpdate} from GitHub and checks it against the published checksums. {linux?'The AppImage replaces itself, keeps the previous copy with an .old ending until the next start, and restarts.':'The installed version then starts the installer and closes. The portable DL.exe replaces itself, keeps the previous copy as DL.exe.old until the next start, and restarts.'} Your profiles and settings stay in place.</p>
   {:else if modal==='Clean cache?'}<p>Delete {cache?bytes(cache.bytes):'the'} cached files DL downloaded or left behind. The installed Player keeps working. A later repair or update downloads packages again.</p>
   {:else if modal==='Import DL settings?'}<p>Choose a DL settings file. It replaces your profiles, preferences, companion programs and, if the file has them, your builds. DL saves your current settings in Exports first. Programs not found on this PC are skipped.</p>
   {:else if modal==='Replace Custom?'}<p>Default is protected. Saving will replace your existing Custom overrides.</p>
   {:else if modal==='Save before launching'}<p>Save the current overrides and launch the dedicated Player.</p>
   {:else}<p>Confirm this change for DL. {modal==='Reset all overrides?'?'You can discard the changes before saving.':'This action cannot be undone.'}</p>{/if}
   <div class="actions">{#if modal!=='Configuration preview'}<button class="btn" type="button" onclick={()=>dialog.close()}>Cancel</button>{/if}<button class="btn accent" type="submit">{modal==='Configuration preview'?'Done':'Confirm'}</button></div>
  </form>
 </dialog>
</div>
