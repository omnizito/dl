<script lang="ts">
 let {label,checked,disabled=false,change}:{label:string,checked:boolean,disabled?:boolean,change:(value:boolean)=>void}=$props()
</script>
<button type="button" class="switch" aria-label={label} role="switch" aria-checked={checked} {disabled} onclick={()=>change(!checked)}><span></span></button>
