import assert from 'node:assert/strict'
import {execFile,spawn} from 'node:child_process'
import {promisify} from 'node:util'
import {once} from 'node:events'
import fs from 'node:fs/promises'
import path from 'node:path'
import os from 'node:os'
import net from 'node:net'
import {setTimeout as delay} from 'node:timers/promises'
import {chromium} from 'playwright'

// Exercise the actual embedded UI. Debugging is enabled only on the test process,
// with a fresh WebView2 profile and a disposable local application directory.
const exe=path.resolve(process.argv[2]||'target/release/DL.exe')
await fs.access(exe)
const root=await fs.mkdtemp(path.join(os.tmpdir(),'DL-test-'))
const home=path.join(root,'DeepwokenLauncher')
const standard=path.join(root,'Roblox','ClientSettings','ClientAppSettings.json')
await fs.mkdir(path.dirname(standard),{recursive:true})
await fs.writeFile(standard,'{"unchanged":true}')
await fs.mkdir('verification',{recursive:true})
const listener=net.createServer()
listener.listen(0,'127.0.0.1')
await once(listener,'listening')
const {port}=listener.address()
await new Promise(resolve=>listener.close(resolve))
const options={windowsHide:true,env:{
 ...process.env,LOCALAPPDATA:root,APPDATA:root,
 WEBVIEW2_USER_DATA_FOLDER:path.join(root,'WebView'),
 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-address=127.0.0.1 --remote-debugging-port='+port
}}
const app=spawn(exe,[],options)
const exit=once(app,'exit')
const endpoint='http://127.0.0.1:'+port
let browser,page
async function retry(fn,timeout=14000){
 const deadline=Date.now()+timeout
 let err
 while(Date.now()<deadline){
  if(app.exitCode!=null)throw new Error('DL exited with '+app.exitCode+'. Close any other copy before testing.')
  try{const val=await fn();if(val)return val}catch(e){err=e}
  await delay(100)
 }
 throw err??new Error('Timed out waiting for test state')
}
try{
 // A cold WebView2 start on a fresh machine can take longer than later steps.
 await retry(async()=> (await fetch(endpoint+'/json/version')).ok,60000)
 browser=await chromium.connectOverCDP(endpoint)
 page=await retry(()=>browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().startsWith('http://tauri.localhost')||p.url().startsWith('https://tauri.localhost')))
 page.setDefaultTimeout(5000)
 const errors=[]
 page.on('pageerror',e=>errors.push(e.message))
 page.on('console',m=>{if(m.type()==='error')console.error(m.text())})
 const button=name=>page.getByRole('button',{name,exact:true})
 const tab=async name=>{await button(name).click();await page.getByRole('heading',{name,exact:true,level:1}).waitFor()}
 const sw=name=>page.getByRole('switch',{name,exact:true})
 const select=async(label,option)=>{
  await button(label).click()
  await page.getByRole('option',{name:option,exact:true}).click()
 }
 const rpc=(method,payload=null)=>page.evaluate(([method,payload])=>window.__TAURI_INTERNALS__.invoke('rpc',{request:{method,payload}}),[method,payload])
 const snapshot=()=>rpc('snapshot')
 await button('Launch Deepwoken').waitFor()
 const first=await snapshot()
 assert.equal(path.resolve(first.path),path.join(home,'Roblox'))
 assert.equal(first.status,'Not installed')
 assert.equal(first.library.profiles.length,7)
 assert.equal(first.running,false)
 assert.equal(first.standard,null)
 await assert.rejects(rpc('source','https://invalid.invalid/'))
 await assert.rejects(rpc('open','C:/'))
 await assert.rejects(rpc('launch',{args:['bad']}))
 await assert.rejects(rpc('import','{"X":"True"}'))
 await assert.rejects(rpc('launchAs','No such profile'),/existing launch profile/)
 await assert.rejects(rpc('program',{remove:0}),/no longer in the list/)
 await assert.rejects(rpc('program',{path:'C:/Windows/notepad.exe'}))
 await assert.rejects(rpc('backup',{import:'C:/Windows/win.ini'}))
 await assert.rejects(rpc('wiki',{search:'mantra'}),/module first/)
 await assert.rejects(rpc('wiki',{url:'https://example.com/'}))
 await assert.rejects(rpc('regions'),/matchmaking first/)
 await assert.rejects(rpc('settings',{...first.settings,wikiKey:'W'}),/Unsupported wiki key/)
 assert.deepEqual(await rpc('notebook','load'),{builds:[]})
 await assert.rejects(rpc('notebook',{save:{builds:[],path:'C:/'}}))
 await assert.rejects(rpc('cache',{clear:'C:/'}))
 assert.deepEqual(await rpc('cache','Measure'),{bytes:0,items:0})
 await retry(async()=>(await snapshot()).settings.seen===first.version)
 assert.deepEqual(first.programs,[])
 await page.screenshot({path:'verification/home.png'})
 console.log('Native startup, local IPC and rejected payloads passed at',await page.evaluate(()=>[innerWidth,innerHeight]))
 await rpc('window','tray')
 await retry(()=>page.locator('#shell').evaluate(el=>el.classList.contains('quiet')))
 const other=spawn(exe,[],options)
 assert.deepEqual(await once(other,'exit'),[0,null])
 await retry(()=>page.locator('#shell').evaluate(el=>!el.classList.contains('quiet')))
 console.log('Tray hide and second-instance restore passed')
 if(process.env.DL_IDLE_TEST==='1'){
  await delay(3000)
  const {stdout}=await promisify(execFile)('powershell.exe',['-NoProfile','-ExecutionPolicy','RemoteSigned','-File',path.resolve('tests/idle.ps1'),String(app.pid)],{windowsHide:true})
  console.log('Idle measurement with test connection active',stdout.trim())
 }
 await select('Active profile','Balanced')
 await retry(async()=> (await snapshot()).library.active==='Balanced')
 await tab('Graphics')
 await page.getByRole('button',{name:/^DirectX 11/}).click()
 await button('Save').click()
 await retry(async()=> (await snapshot()).library.profiles[2].flags.FFlagDebugGraphicsPreferD3D11==='True')
 for (const [label,identifier] of [
  ['Vulkan','FFlagDebugGraphicsPreferVulkan'],
  ['OpenGL','FFlagDebugGraphicsPreferOpenGL'],
  ['Automatic',null],
  ['DirectX 11','FFlagDebugGraphicsPreferD3D11']
 ]){
  await page.getByRole('button',{name:new RegExp('^'+label+' ')}).click()
  await button('Save').click()
  await retry(async()=>{
   const flags=(await snapshot()).library.profiles[2].flags
   const rendererKeys=Object.keys(flags).filter(key=>key.startsWith('FFlagDebugGraphicsPrefer'))
   return flags.DFIntTextureQualityOverride==='2' &&
    (identifier ? rendererKeys.length===1 && flags[identifier]==='True' : rendererKeys.length===0)
  })
 }
 assert.equal(await page.getByRole('button',{name:/^DirectX 12 /}).isDisabled(),true)
 await sw('Quality level').click()
 const quality=page.getByRole('slider',{name:'Quality level value'})
 assert.equal(await quality.inputValue(),'11')
 await quality.press('Home')
 assert.equal(await quality.inputValue(),'1')
 await quality.press('End')
 assert.equal(await quality.inputValue(),'21')
 await quality.fill('17')
 await button('Save').click()
 await retry(async()=> (await snapshot()).library.profiles[2].flags.DFIntDebugFRMQualityLevelOverride==='17')
 await tab('Optimization')
 assert.equal(await quality.inputValue(),'17')
 await sw('Quality level').click()
 await button('Save').click()
 await retry(async()=> !(await snapshot()).library.profiles[2].flags.DFIntDebugFRMQualityLevelOverride)
 assert.equal(await quality.count(),0)
 await tab('FastFlags')
 await page.getByRole('searchbox').fill('Texture quality')
 assert.equal(await page.locator('article').count(),1)
 assert.equal(await sw('Texture quality').getAttribute('aria-checked'),'true')
 await tab('Optimization')
 await sw('Reduce texture workload').click()
 await page.keyboard.press('Control+s')
 await retry(async()=>!(await snapshot()).library.profiles[2].flags.DFIntTextureQualityOverride)
 await tab('FastFlags')
 await button('Use at your own risk').click()
 await sw('No fog').click()
 await sw('Grass rendering distance').click()
 const grass=page.getByRole('spinbutton',{name:'FIntFRMMaxGrassDistance'})
 assert.equal(await grass.inputValue(),'0')
 await grass.fill('1001')
 await grass.press('Tab')
 await page.getByText('Use a whole number from 0 through 1000.').first().waitFor()
 await grass.fill('250')
 await grass.press('Tab')
 await button('Save').click()
 await retry(async()=>{
  const flags=(await snapshot()).library.profiles[2].flags
  return flags.FFlagDebugSkyGray==='True'&&flags.DFFlagDebugPauseVoxelizer==='True'&&flags.FIntFRMMaxGrassDistance==='250'&&flags.FIntFRMMinGrassDistance==='0'
 })
 await button('Editor').click()
 await button('Paste').click()
 await page.getByRole('textbox',{name:'JSON or single lines'}).fill('"FIntDebugForceMSAASamples": 2,\nFFlagNotOnTheAllowlist=True')
 await button('Confirm').click()
 await page.getByText('skipped 1 not on the Roblox allowlist',{exact:false}).waitFor()
 await button('Save').click()
 await retry(async()=>{
  const flags=(await snapshot()).library.profiles[2].flags
  return flags.FIntDebugForceMSAASamples==='2'&&!('FFlagNotOnTheAllowlist' in flags)
 })
 await button('Export JSON file').click()
 const flagFile=await retry(async()=> (await fs.readdir(path.join(home,'Exports'))).find(f=>f.startsWith('fastflags-')))
 assert.equal(JSON.parse(await fs.readFile(path.join(home,'Exports',flagFile),'utf8')).FFlagDebugSkyGray,'True')
 await button('Delete all FastFlags').click()
 await button('Confirm').click()
 await button('Save').click()
 await retry(async()=> !Object.keys((await snapshot()).library.profiles[2].flags).length)
 await button('Reviewed').click()
 console.log('Risk presets, range validation, FastFlag editor import and export passed')
 await tab('Profiles')
 await button('Duplicate').click()
 await page.getByRole('textbox').fill('UI test')
 await button('Confirm').click()
 await retry(async()=> (await snapshot()).library.active==='UI test')
 await button('Export profile').click()
 const file=await retry(async()=> (await fs.readdir(path.join(home,'Exports'))).find(f=>f.startsWith('profile-')))
 const profile=JSON.parse(await fs.readFile(path.join(home,'Exports',file),'utf8'))
 assert.equal(profile.name,'UI test')
 await page.locator('input[type=file]').first().setInputFiles(path.join(home,'Exports',file))
 await button('Confirm').click()
 await retry(async()=> (await snapshot()).library.active==='UI test copy')
 await button('Delete').click()
 await button('Confirm').click()
 await retry(async()=> (await snapshot()).library.active==='Default')
 const code='DL1-'+Buffer.from(JSON.stringify({n:'Shared',f:{FFlagDebugSkyGray:'True',DFFlagDebugPauseVoxelizer:'True'}})).toString('base64url')
 await button('Import code').click()
 await page.getByRole('textbox',{name:'Profile code'}).fill(code)
 await button('Confirm').click()
 await page.getByRole('textbox',{name:'Profile name'}).waitFor()
 await button('Confirm').click()
 await retry(async()=>{const s=await snapshot();return s.library.active==='Shared'&&s.library.profiles.at(-1).flags.FFlagDebugSkyGray==='True'})
 await button('Delete').click()
 await button('Confirm').click()
 await retry(async()=> (await snapshot()).library.active==='Default')
 console.log('Profile creation, synchronization, export, import, share code and deletion passed')
 await tab('Diagnostics')
 await page.getByText('No sessions recorded.',{exact:false}).waitFor()
 await button('Refresh hardware').click()
 await tab('Settings')
 await button('Appearance').click()
 await select('Theme','Light')
 await retry(async()=> (await snapshot()).settings.theme==='Light')
 await sw('Reduce motion').click()
 await retry(async()=> (await snapshot()).settings.motion)
 await sw('Performance Mode').click()
 await retry(async()=> (await snapshot()).settings.performance)
 assert.equal(JSON.parse(await fs.readFile(path.join(home,'Configuration/settings.json'),'utf8')).settings.theme,'Light')
 await page.screenshot({path:'verification/appearance.png'})
 await button('Roblox installation').click()
 await button('Install Player').waitFor()
 await page.getByText('Nothing to clean.',{exact:false}).waitFor()
 if(process.env.DL_LIVE_TEST==='1'){
  await button('Check for updates').click()
  await retry(async()=> (await snapshot()).latest,30000)
  await button('Install Player').click()
  await button('Cancel').click()
  await retry(async()=>await button('Repair').isEnabled(),30000)
  assert.equal((await snapshot()).installed,null)
  await button('Repair').click()
  await retry(async()=> (await snapshot()).installed && await button('Verify files').isEnabled(),180000)
  await button('Verify files').click()
  await retry(async()=> (await snapshot()).log.some(entry=>entry.includes('inventory and signature verified')),60000)
  await button('Uninstall').click()
  await button('Confirm').click()
  await retry(async()=> (await snapshot()).status==='Not installed',30000)
  console.log('Live native update check, cancel, repair, verification and uninstall passed')
 }
 await button('Advanced').click()
 await button('Reset settings').click()
 await button('Confirm').click()
 await retry(async()=> (await snapshot()).settings.theme==='Dark')
 const cdp=await page.context().newCDPSession(page)
 const pages=['Home','FastFlags','Graphics','Optimization','Profiles','Diagnostics','Settings','Modules',"What's new"]
 const overflow=[]
 for(const [width,height,deviceScaleFactor] of [[1080,730,1],[864,584,1.25],[760,530,1.5]]){
  await cdp.send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor,mobile:false})
  for(const name of pages){
   await tab(name)
   await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))))
   const extra=await page.locator('main').evaluate(el=>el.scrollWidth-el.clientWidth)
   if(extra>2)overflow.push({width,name,extra})
   if(width===760 && name==='Graphics')await page.screenshot({path:'verification/compact.png'})
  }
 }
 assert.deepEqual(overflow,[])
 await cdp.send('Emulation.clearDeviceMetricsOverride')
 await tab('Home')
 await page.keyboard.press('Alt+2')
 await page.getByRole('heading',{name:'FastFlags',level:1}).waitFor()
 await button('Active profile').click()
 await page.keyboard.press('End')
 await page.keyboard.press('Enter')
 await retry(async()=> (await snapshot()).library.active==='UI test')
 assert.deepEqual(errors,[])
 assert.equal(await fs.readFile(standard,'utf8'),'{"unchanged":true}')
 console.log('Seven views at three sizes, theme, reduced motion, keyboard navigation and isolation passed')
 await button('Close').click({noWaitAfter:true}).catch(()=>{})
 await Promise.race([exit,delay(2500)])
 assert.equal(app.exitCode,0)
}catch(e){
 if(page&&!page.isClosed()){
  console.error((await page.locator('body').innerText({timeout:2000}).catch(()=>'' )).slice(0,1200))
  await page.screenshot({path:'verification/failure.png',timeout:3000}).catch(()=>{})
 }
 throw e
}finally{
 await browser?.close().catch(()=>{})
 if(app.exitCode==null){app.kill();await exit}
 const real=await fs.realpath(root)
 assert.equal(path.dirname(real),await fs.realpath(os.tmpdir()))
 assert.ok(path.basename(real).startsWith('DL-test-'))
 await fs.rm(real,{recursive:true,maxRetries:10,retryDelay:200})
}
