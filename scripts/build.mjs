import fs from 'node:fs/promises'
import esbuild from 'esbuild'
import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
const require=createRequire(import.meta.url)
const svelte=require('svelte/compiler'),tailwind=require('tailwindcss')
const candidates=new Set()
// Release notes for the What's new page, newest first, without the file table.
const notes=[]
for(const file of await fs.readdir('.github/release-notes')){
 const m=/^v(\d+)\.(\d+)\.(\d+)\.md$/.exec(file)
 if(!m)continue
 const text=(await fs.readFile('.github/release-notes/'+file,'utf8')).replace(/\r/g,'').split('\n## Files')[0].trim()
 notes.push({version:m.slice(1).join('.'),key:m.slice(1).map(Number),text})
}
notes.sort((a,b)=>b.key[0]-a.key[0]||b.key[1]-a.key[1]||b.key[2]-a.key[2])
const app=await esbuild.build({
 entryPoints:['./web/main.ts'],define:{__NOTES__:JSON.stringify(notes.map(({version,text})=>({version,text})))},format:'iife',minify:true,write:false,bundle:true,target:'chrome110',conditions:['browser','production'],legalComments:'none',
 plugins:[{name:'svelte5',setup(build){
 // Confine module lookup to the project without crawling parent directories.
 build.onResolve({filter:/.*/},({path:id,importer})=>{
  let name
  if(id.startsWith('.')){
   name=path.resolve(importer?path.dirname(importer):'.',id)
   if(!path.extname(name))name+='.ts'
  }else if(id==='lucide') name=path.resolve('node_modules/lucide/dist/esm/lucide.js')
  else if(id==='svelte')name=path.resolve('node_modules/svelte/src/index-client.js')
  else if(id.startsWith('esm-env/'))name=path.resolve('node_modules/esm-env/'+(id==='esm-env/browser'?'true':'false')+'.js')
  else if(id.startsWith('#')) name=createRequire(importer).resolve(id)
  else name=fileURLToPath(import.meta.resolve(id))
  return {path:name,namespace:'project',sideEffects:!name.includes('lucide')}
 })
 build.onLoad({filter:/\.(ts|m?js|json)$/,namespace:'project'},async({path:p})=>({contents:await fs.readFile(p,'utf8'),loader:path.extname(p).slice(1).replace('mjs','js')}))
 build.onLoad({filter:/\.svelte$/},async({path})=>{
  const source=await fs.readFile(path,'utf8')
  for(const name of source.match(/[\w-]+/g)||[])candidates.add(name)
  const {js,warnings}=svelte.compile(source,{filename:path,generate:'client',dev:false})
  for(const w of warnings)console.warn(w.filename+':'+w.start?.line+' '+w.message)
  return {contents:js.code,loader:'js'}
 })
 }}]
})
const tw=await tailwind.compile('@tailwind utilities;')
const style=(await fs.readFile('web/style.css','utf8')).replace('/* utilities */',tw.build([...candidates]))
const data=async(name,type)=>'data:'+type+';base64,'+(await fs.readFile('assets/'+name)).toString('base64')
const css=style.replaceAll('$font',await data('inter.woff2','font/woff2')).replaceAll('$art',await data('deepwoken.webp','image/webp')).replaceAll('$logo',await data('mark.svg','image/svg+xml'))
const js=app.outputFiles[0].text.replaceAll('</script','<\\/script')
const csp="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src ipc: http://ipc.localhost https://ipc.localhost; base-uri 'none'; form-action 'none'"
const html='<!doctype html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="'+csp+'"><meta name="viewport" content="width=device-width, initial-scale=1"><title>DL · Deepwoken Launcher</title><style>'+css+'</style></head><body><div id="app"></div><script>'+js+'</script></body></html>'
if(Buffer.byteLength(html)>1800000)throw Error('Exceeds WebView2 inline budget')
await fs.mkdir('dist',{recursive:true})
await fs.writeFile('dist/index.html',html)
console.log('Compiled Svelte '+svelte.VERSION+' • '+Math.round(Buffer.byteLength(html)/1024)+' KiB including art and font')
