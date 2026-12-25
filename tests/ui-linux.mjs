// Exercise the packaged Linux program through WebKitGTK's own WebDriver, with a disposable
// home folder and a stand-in for flatpak. Run it in a private display and D-Bus session:
//   xvfb-run -a dbus-run-session -- node tests/ui-linux.mjs [path to DL]
// Without FUSE, set APPIMAGE_EXTRACT_AND_RUN=1 to test an AppImage.
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import fs from 'node:fs/promises'
import net from 'node:net'
import os from 'node:os'
import path from 'node:path'
import {setTimeout as delay} from 'node:timers/promises'

const exe=path.resolve(process.argv[2]||'target/release/DL')
await fs.access(exe)
const root=await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(),'DL-test-')))
const stub=path.join(root,'stub'),home=path.join(root,'home'),data=path.join(home,'.local/share/DeepwokenLauncher')
for(const dir of [path.join(stub,'bin'),home,path.join(home,'.var/app/org.vinegarhq.Sober/config/sober')])await fs.mkdir(dir,{recursive:true})
await fs.copyFile('tests/flatpak-stub.sh',path.join(stub,'bin/flatpak'))
await fs.writeFile(path.join(stub,'build'),'1');await fs.writeFile(path.join(stub,'delay'),'0')
// The user's own Sober settings must never change.
const own=path.join(home,'.var/app/org.vinegarhq.Sober/config/sober/config.json')
await fs.writeFile(own,'{"unchanged":true}')
await fs.mkdir('verification',{recursive:true})
const env={...process.env,HOME:home,PATH:path.join(stub,'bin')+':'+process.env.PATH,DL_STUB:stub,TAURI_WEBVIEW_AUTOMATION:'true',LIBGL_ALWAYS_SOFTWARE:'1'}
for(const name of ['XDG_DATA_HOME','XDG_CONFIG_HOME','XDG_CACHE_HOME','WAYLAND_DISPLAY','XDG_SESSION_TYPE'])delete env[name]

const listener=net.createServer().listen(0,'127.0.0.1')
await once(listener,'listening')
const {port}=listener.address()
await new Promise(resolve=>listener.close(resolve))
const driver=spawn('WebKitWebDriver',['--port='+port],{env,stdio:'inherit'})
let session
async function send(method,route,body){
 const reply=await fetch(`http://127.0.0.1:${port}${route}`,{method,body:body&&JSON.stringify(body)})
 const {value}=await reply.json()
 if(!reply.ok)throw Error(value?.message||value?.error||'WebDriver error')
 return value
}
const call=(method,route,body)=>send(method,`/session/${session}${route}`,body)
const run=(fn,...args)=>call('POST','/execute/sync',{script:`return (${fn})(...arguments)`,args})
async function retry(fn,timeout=12000,what=''){
 const deadline=Date.now()+timeout
 let error
 while(Date.now()<deadline){
  try{const v=await fn();if(v)return v}catch(e){error=e}
  await delay(80)
 }
 throw error??Error('Timed out waiting for '+(what||fn))
}
async function rpc(method,payload=null){
 const r=await call('POST','/execute/async',{script:`const done=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('rpc',{request:{method:arguments[0],payload:arguments[1]}}).then(ok=>done({ok}),e=>done({error:String(e)}))`,args:[method,payload]})
 if('error' in r)throw Error(r.error)
 return r.ok
}
const snapshot=()=>rpc('snapshot')
/** The visible control with this role and accessible name. */
const find=(role,name)=>run((role,name)=>{
 const scope=document.querySelector('dialog[open]')??document
 const query={button:'button:not([role])',switch:'[role=switch]',option:'[role=option]',heading:'h1'}[role]
 return [...scope.querySelectorAll(query)].find(e=>(e.getAttribute('aria-label')??e.innerText).trim()===name&&e.getClientRects().length)??null
},role,name)
const id=e=>e['element-6066-11e4-a52e-4f735466cecf']
async function click(name,role='button'){
 const e=await retry(()=>find(role,name),8000,role+' '+name)
 await retry(()=>call('GET',`/element/${id(e)}/enabled`),8000,name+' to be enabled')
 await call('POST',`/element/${id(e)}/click`,{})
}
const tab=async name=>{await click(name);await retry(()=>find('heading',name),8000,'page '+name)}
const text=()=>run(()=>document.body.innerText)
const see=what=>retry(async()=>(await text()).includes(what),10000,JSON.stringify(what))
const shot=async name=>fs.writeFile(`verification/linux-${name}.png`,Buffer.from(await call('GET','/screenshot'),'base64'))
const calls=async()=>(await fs.readFile(path.join(stub,'calls'),'utf8')).trim().split('\n')
const again=(...args)=>once(spawn(exe,args,{env,stdio:'ignore'}),'exit')
try{
 await retry(async()=>(await send('GET','/status')).ready)
 session=(await send('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:exe,args:[]}}}})).sessionId
 await retry(()=>find('button','Launch Deepwoken'),20000)
 const first=await snapshot()
 assert.equal(first.platform,'linux')
 assert.equal(first.path,path.join(data,'Roblox'))
 assert.equal(first.status,'Not installed')
 assert.equal(first.globalKey,true)
 // Only the AppImage replaces itself. A package or a plain build opens the release page.
 assert.equal(first.selfUpdate,exe.endsWith('.AppImage'))
 assert.notEqual(first.hardware['Total RAM'],'Unavailable')
 for(const [method,payload] of [['source','https://invalid.invalid/'],['open','/etc'],['launch',{args:['bad']}],['import','{"X":"True"}'],['program',{path:'/bin/sh'}],['backup',{import:'/etc/passwd'}],['companion','Detect'],['wiki',{search:'x'}]])
  await assert.rejects(rpc(method,payload),undefined,method)
 await see('Installs a private copy of Sober')
 await shot('home')
 console.log('Startup, local IPC and rejected payloads passed')

 await tab('Graphics')
 assert.ok(!(await text()).includes('DirectX'))
 await rpc('library',{...first.library,active:'Balanced'})
 const library=(await snapshot()).library
 library.profiles.find(p=>p.name==='Balanced').flags.FFlagDebugGraphicsPreferOpenGL='True'
 await rpc('library',library)

 // Install and launch, with the private configuration and the fixed link only.
 await tab('Home')
 await click('Launch Deepwoken')
 await retry(async()=>(await snapshot()).running,15000,'the Player to run')
 await see('Player running')
 const sober=path.join(data,'Roblox/home/.var/app/org.vinegarhq.Sober/config/sober/config.json')
 const config=JSON.parse(await fs.readFile(sober,'utf8'))
 assert.equal(config.use_opengl,true)
 assert.equal(config.fflags.DFIntTextureQualityOverride,'2')
 assert.equal((await fs.readFile(path.join(stub,'running'),'utf8')).trim(),path.join(data,'Roblox/home'))
 assert.ok((await calls()).includes('run --user --branch=stable org.vinegarhq.Sober roblox://placeId=4111023553'))
 assert.equal((await fs.stat(path.join(data,'Roblox'))).mode&0o777,0o700)
 await assert.rejects(rpc('uninstall'),/Close/)
 await fs.writeFile(path.join(stub,'close'),'')
 await retry(async()=>!(await snapshot()).running,8000,'the Player to close')
 await see('Dedicated Player closed')
 console.log('Install, launch and close passed')

 await tab('Settings')
 assert.ok(!(await text()).includes('Deepbind'))
 await click('Roblox installation')
 await see('closed-source community app')
 await shot('installation')
 const program=path.join(data,'Roblox/flatpak/app/org.vinegarhq.Sober/x86_64/stable','1'.padStart(64,'0'),'files/bin/sober')
 await click('Verify files');await see('Verified the signed Player')
 await fs.writeFile(program,'bad')
 await click('Verify files');await see('Repair required')
 await click('Repair');await retry(async()=>(await snapshot()).status==='Ready',10000,'the repair')
 await fs.writeFile(path.join(stub,'build'),'2')
 await click('Check for updates');await see('1.7.2')
 await retry(async()=>(await snapshot()).status==='Update available')
 await fs.writeFile(path.join(stub,'delay'),'30')
 await click('Update');await click('Cancel');await see('Installation cancelled')
 await fs.writeFile(path.join(stub,'delay'),'0')
 await click('Update');await retry(async()=>(await snapshot()).installed==='1.7.2',10000,'the update')
 await click('Uninstall');await see('including its sign-in');await click('Confirm')
 await retry(async()=>(await snapshot()).status==='Not installed',8000,'the removal')
 await assert.rejects(fs.access(path.join(data,'Roblox')))
 console.log('Verify, tamper report, repair, update, cancel and uninstall passed')

 const startup=path.join(home,'.config/autostart/dl-deepwoken-launcher.desktop')
 await click('General');await click('Launch at login','switch')
 await retry(async()=>(await fs.readFile(startup,'utf8')).includes(`Exec="${exe}"\n`))
 await click('Launch at login','switch')
 await retry(()=>fs.access(startup).then(()=>false,()=>true))
 await click('Advanced');await click('Create shortcut');await see('Added Deepwoken')
 assert.ok((await fs.readFile(path.join(home,'.local/share/applications/deepwoken-dl.desktop'),'utf8')).includes(`Exec="${exe}" --launch\n`))
 await assert.rejects(fs.access(path.join(home,'.config/mimeapps.list')))
 console.log('Startup entry and menu entry passed')

 await tab('Modules');await click('Deepwoken Wiki','switch')
 await see('Works while you play')
 await tab('Home');await rpc('window','tray')
 await once(spawn('xdotool',['key','F8'],{env}),'exit')
 await retry(()=>find('heading','Modules'),5000,'the wiki key')
 await tab('Home');await rpc('window','tray')
 assert.deepEqual(await again('--wiki'),[0,null])
 await retry(()=>find('heading','Modules'),5000,'--wiki')
 await tab('Home');await rpc('window','tray')
 assert.deepEqual(await again(),[0,null])
 await retry(()=>run(()=>!document.querySelector('#shell').classList.contains('quiet')),5000,'the window to return')
 console.log('Wiki key, --wiki and second instance passed')

 // Builds from a Deepwoken Builder file, with invented data in its format.
 const choose=(name,body)=>run((name,body)=>{
  const input=document.querySelector('main input[type=file]'),d=new DataTransfer()
  d.items.add(new File([typeof body==='string'?body:JSON.stringify(body)],name));input.files=d.files;input.dispatchEvent(new Event('change',{bubbles:true}));return true
 },name,body)
 const planned={version:3,author:{id:'1',name:'Someone'},stats:{buildName:'Frost test',buildDescription:'Plan',traits:{Vitality:6,Erudition:0},meta:{Race:'Capra',Oath:'Silentheart',Murmur:'Ardour',Origin:'Castaway',Bell:'None',Outfit:'Black Diver'},boon1:'None'},
  attributes:{base:{Strength:40,Agility:0},weapon:{'Heavy Wep.':75},attunement:{Frostdraw:100,Unknown:9}},content:{notes:'Line one\nLine two'},talents:['Alpha Card','Beta Card','alpha card'],mantras:['Ice Test'],weapons:'Test Blade'}
 await tab('Modules');await click('Open builds')
 await click('Import build');await see('Download JSON')
 await choose('frost.json',planned)
 await see('Build imported');await delay(700)
 const first1=(await rpc('notebook','load')).builds[0]
 assert.deepEqual(first1,{name:'Frost test',aspect:'Capra',oath:'Silentheart',weapon:'Test Blade',armor:'Black Diver',attributes:{Frostdraw:100,'Heavy Weapon':75,Strength:40},
  mantras:['Ice Test'],talents:['Alpha Card','Beta Card'],notes:'Plan\n\nLine one\nLine two\n\nOrigin: Castaway\nMurmur: Ardour\nTraits: Vitality 6'})
 await click('Compare')
 await choose('other.json',{...planned,stats:{...planned.stats,buildName:'Other plan'},attributes:{base:{Strength:55},weapon:{},attunement:{Frostdraw:100}},talents:['Beta Card','Gamma Card']})
 await see('Only in Other plan · 1');await see('40 → 55');await see('75 → 0');await see('Only in this build · 1')
 await shot('compare')
 await choose('character.json',{Name:'Mine',Level:12,Oath:'Silentheart',Talents:{'Alpha Card':{Source:'Owned'}},Mantras:[]})
 await see('Power 12');await see('Missing · 1')
 await choose('link.txt','https://deepwoken.co/builder?id=XXXXXXXX')
 await see('cannot open Deepwoken Builder links')
 await click('Builds');await click('Import build');await choose('bad.json','{"a":1}');await see('No talents found')
 assert.equal((await rpc('notebook','load')).builds.length,1)
 // A saved build can be the other side of the comparison.
 await choose('second.json',{...planned,stats:{...planned.stats,buildName:'Second plan'},talents:['Gamma Card']})
 // The comparison stays open from the build before.
 await see('Compare this build')
 for(const part of ['Pasted text or file','1. Frost test'])await retry(()=>run(part=>{const b=[...document.querySelectorAll('main button')].find(b=>b.innerText.trim()===part&&b.getClientRects().length);b?.click();return !!b},part),5000,part)
 await see('Only in Frost test · 2')
 console.log('Deepwoken Builder import and comparisons passed')

 const overflow=[]
 for(const [width,height] of [[1080,730],[864,584],[760,530]]){
  await call('POST','/window/rect',{width,height})
  await delay(250)
  for(const name of ['Home','FastFlags','Graphics','Optimization','Profiles','Diagnostics','Settings','Modules',"What's new"]){
   await tab(name)
   const extra=await run(()=>{const m=document.querySelector('main');return m.scrollWidth-m.clientWidth})
   if(extra>2)overflow.push({width,name,extra})
   // Let the page transition finish before the picture is taken.
   if(width===760&&name==='Graphics'){await delay(600);await shot('compact')}
  }
 }
 assert.deepEqual(overflow,[])
 assert.equal(await fs.readFile(own,'utf8'),'{"unchanged":true}')
 console.log('Views at three sizes and isolation from the user\'s own Sober passed')
}catch(e){
 if(session){console.error((await text().catch(()=>'')).slice(0,1500));await shot('failure').catch(()=>{})}
 throw e
}finally{
 await fs.writeFile(path.join(stub,'close'),'')
 if(session)await call('DELETE','').catch(()=>{})
 driver.kill();await once(driver,'exit')
 assert.ok(path.basename(root).startsWith('DL-test-'))
 await fs.rm(root,{recursive:true,maxRetries:10,retryDelay:200})
}
