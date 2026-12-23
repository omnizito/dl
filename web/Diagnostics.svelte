<script lang="ts">
 import {api,type Snapshot,type Preferences,type Session} from './model'
 import Icon from './Icon.svelte'
 import Select from './Select.svelte'
 import Switch from './Switch.svelte'
 let {snap,command,preference,busy}:{snap:Snapshot,command:(m:string,p?:unknown)=>Promise<unknown>,preference:(patch:Partial<Preferences>)=>void,busy:boolean}=$props()
 let a=$state(0),b=$state(1)
 let labels=$derived(snap.sessions.map((s,i)=>'#'+(snap.sessions.length-i)+' · '+s.profile+' · '+new Date(s.time).toLocaleString('en-GB')))
 let linux=$derived(snap.platform==='linux')
 let requested=$derived(api(snap.library.profiles.find(p=>p.name===snap.library.active)?.flags??{}))
 function metric(n?:number|null,s=''){return n==null?'Unavailable':n.toFixed(1)+s}
</script>
{#snippet line(name:string,v:string)}
 <div class="line"><span>{name}</span><b>{v}</b></div>
{/snippet}
{#snippet record(s:Session)}
 <div class="session">
  <small>{s.version} · {s.api} requested · PID {s.pid}</small>
  {@render line('Duration',metric(s.duration,' s'))}
  {@render line('Player CPU',metric(s.cpu,' %'))}
  {@render line('Peak RAM',metric(s.ram,' MiB'))}
  {@render line('Player GPU','Unavailable')}
  {@render line('Average FPS',metric(s.fps))}
  {@render line('1% low',metric(s.low))}
  {@render line('0.1% low',metric(s.lowPointOne))}
  {#if s.frames?.length}
   <svg viewBox="0 0 300 80" class="chart" role="img" aria-label="Frame time in milliseconds">
    <polyline stroke="currentColor" fill="none" points={s.frames.map((v,i)=>[i*299/Math.max(1,s.frames!.length-1),78-75*v/Math.max(...s.frames!)] .join(',')).join(' ')}/>
   </svg><small>Frame time · peak {metric(Math.max(...s.frames),' ms')}</small>
  {:else}<small>Frame time · Unavailable</small>{/if}
  <details><summary>Recorded settings</summary><pre>{JSON.stringify(s.flags,null,2)}</pre></details>
 </div>
{/snippet}
<div class="bottom">
 <section class="pane info"><div class="head"><h3><Icon name="Cpu"/>Hardware</h3><button class="icon" aria-label="Refresh hardware" onclick={()=>command('refresh')} disabled={busy}><Icon name="RefreshCw"/></button></div>
  {#each Object.entries(snap.hardware) as [k,v]}{@render line(k,v)}{/each}
 </section>
 <section class="pane info"><h3><Icon name="ShieldCheck"/>Installation</h3>
  {@render line('Dedicated',snap.installed??'Not installed')}
  {@render line(linux?'Your own Sober':'Standard',snap.standard??'Not found')}
  {@render line('Requested API',requested)}
  {@render line('Detected API','Unavailable')}
  {@render line('Flags',snap.blocked.length?snap.blocked.length+' blocked':snap.checked?'Rechecked':'Bundled review')}
  <code>{snap.path}</code>
  <p>{snap.status==='Repair required'?'Repair required.':linux?'Separate files, settings and sign-in.':'Separate location. Shared Roblox user data may persist.'}</p>
 </section>
</div>
<section class="pane settings">
 <h3><Icon name="ChartNoAxesCombined"/>Session comparison</h3>
 <div class="setting"><div><strong>Record next launches</strong><p>{snap.settings.close?'Disable Close after launching to record.':'Sample Player CPU and RAM every two seconds until exit. No hooks or overlays.'}</p></div><Switch label="Record sessions" checked={snap.settings.record} disabled={snap.settings.close} change={v=>preference({record:v})}/></div>
 <p>Run the same route with two profiles. {#if linux}Frame times are not available on Linux, because PresentMon only exists on Windows.{:else}For frame times, attach a single-process PresentMon CSV to session A. Include only the matching Player session and swap chain.{/if}</p>
 {#if snap.sessions.length}
  <div class="bottom">
   {#each [a,b] as i,col}
    <div class="min-w-0">
     <h4>Session {col?'B':'A'}</h4>
     {#if snap.sessions[i]}
      <Select label={'Session '+(col?'B':'A')} value={labels[i]} options={labels} change={v=>{if(col)b=labels.indexOf(v);else a=labels.indexOf(v)}}/>
      {@render record(snap.sessions[i])}
     {:else}<p>Record another session for comparison.</p>{/if}
    </div>
   {/each}
  </div>
  <div class="actions">{#if !linux}<button class="btn" disabled={busy} onclick={()=>command('frames',snap.sessions[a]?.time)}><Icon name="Upload"/>Attach frame CSV</button>{/if}<button class="btn" disabled={busy} onclick={()=>command('csv')}><Icon name="Download"/>Export CSV</button></div>
 {:else}<p class="empty">No sessions recorded. FPS, lows, frame time and GPU usage are unavailable.</p>{/if}
</section>
<section class="pane settings"><div class="head"><h3><Icon name="FileText"/>DL activity</h3><button class="btn" onclick={()=>command('open','Logs')} disabled={busy}>Open logs</button></div><pre>{snap.log.join('\n')||'No activity recorded.'}</pre></section>
