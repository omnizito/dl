<script lang="ts">
 import {House,Flag,Monitor,Gauge,Layers,Activity,Settings2,PanelLeft,ChevronDown,ChevronRight,ChevronUp,Play,RefreshCw,Minus,Square,X,Cpu,MemoryStick,Box,HardDrive,Check,ArrowUpRight,Download,Upload,Undo2,Search,SlidersHorizontal,Plus,Copy,Pencil,Trash2,FolderOpen,ShieldCheck,Sun,Moon,Info,CheckCheck,TriangleAlert,ScanLine,AudioLines,Gamepad2,Ellipsis,RotateCcw,CodeXml,Save,ArrowLeftRight,Image,Palette,MousePointer2,Waves,LoaderCircle,Clock,ChartNoAxesCombined,FileText,ArrowRight,CircleCheck,CloudDownload,MonitorCog,Settings,FileJson,Timer,History,Menu,ChevronsUpDown,Expand,Grip,Shield,SlidersVertical,LayoutGrid,Haze,Share2,ClipboardPaste,Sparkles,Eraser,Puzzle,BookOpen,ArrowLeft,Hammer} from 'lucide'
 const icons={House,Flag,Monitor,Gauge,Layers,Activity,Settings2,PanelLeft,ChevronDown,ChevronRight,ChevronUp,Play,RefreshCw,Minus,Square,X,Cpu,MemoryStick,Box,HardDrive,Check,ArrowUpRight,Download,Upload,Undo2,Search,SlidersHorizontal,Plus,Copy,Pencil,Trash2,FolderOpen,ShieldCheck,Sun,Moon,Info,CheckCheck,TriangleAlert,ScanLine,AudioLines,Gamepad2,Ellipsis,RotateCcw,CodeXml,Save,ArrowLeftRight,Image,Palette,MousePointer2,Waves,LoaderCircle,Clock,ChartNoAxesCombined,FileText,ArrowRight,CircleCheck,CloudDownload,MonitorCog,Settings,FileJson,Timer,History,Menu,ChevronsUpDown,Expand,Grip,Shield,SlidersVertical,LayoutGrid,Haze,Share2,ClipboardPaste,Sparkles,Eraser,Puzzle,BookOpen,ArrowLeft,Hammer}
 let {name,size=18,solid=false}:{name:string,size?:number,solid?:boolean}=$props()
</script>
<svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill={solid?'currentColor':'none'} stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
 {#each icons[name as keyof typeof icons]??[] as [tag,attrs]}
 <svelte:element this={tag} {...attrs}/>
 {/each}
</svg>
