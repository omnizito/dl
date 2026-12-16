<script lang="ts">
 import Icon from './Icon.svelte'
 let {label,value,options,change,disabled=false}:{label:string,value:string,options:string[],change:(v:string)=>void,disabled?:boolean}=$props()
 let trigger:HTMLButtonElement
 let list=$state<HTMLDivElement>()
 let open=$state(false)
 function close(){open=false;trigger?.focus()}
 function show(){
  if(open){close();return}
  open=true
  requestAnimationFrame(()=>{
    if(!list||!trigger)return
    if(!list.matches(':popover-open'))list.showPopover()
    const box=trigger.getBoundingClientRect()
    const width=Math.min(Math.max(174,box.width,list.offsetWidth),innerWidth-24)
    list.style.width=width+'px';list.style.left=Math.max(10,Math.min(box.left,innerWidth-width-12))+'px'
    const up=box.bottom+list.offsetHeight+12>innerHeight&&box.top>innerHeight-box.bottom
    list.style.top=(up?Math.max(8,box.top-list.offsetHeight-6):box.bottom+6)+'px'
    list.querySelectorAll('button')[Math.max(0,options.indexOf(value))]?.focus()
  })
 }
 function key(e:KeyboardEvent){
   if(e.key==='Escape'){e.preventDefault();close()}
   if(e.key==='Tab'){open=false}
   if(!open||!list||!['ArrowDown','ArrowUp','Home','End'].includes(e.key))return
   e.preventDefault()
   const buttons=[...list.querySelectorAll('button')]
   const i=buttons.findIndex(b=>b===document.activeElement)
   buttons[e.key==='Home'?0:e.key==='End'?buttons.length-1:(i+(e.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus()
 }
</script>
<svelte:window onresize={()=>open=false} onkeydown={e=>{if(open)key(e)}} onpointerdown={e=>{if(open&&!list?.contains(e.target as Node)&&!trigger?.contains(e.target as Node))open=false}}/>
<button class="select" type="button" bind:this={trigger} aria-label={label} aria-haspopup="listbox" aria-expanded={open} {disabled} onclick={show}><span class="truncate">{value}</span><Icon name="ChevronDown" size={15}/></button>
{#if open}
 <div popover="manual" class="select-list" role="listbox" aria-label={label} tabindex="-1" bind:this={list}>
 {#each options as option}
 <button role="option" aria-selected={value===option} onclick={()=>{change(option);close()}}><span>{option}</span>{#if value===option}<Icon name="Check" size={15}/>{/if}</button>
 {/each}
 </div>
{/if}
