import sharp from 'sharp'
import fs from 'node:fs/promises'
const mark=await fs.readFile('assets/mark.svg','utf8')
const art=mark.replace('<path', '<rect width="64" height="64" rx="15" fill="#0a222e"/><g transform="translate(4 4) scale(.875)"><path').replace('</svg>','</g></svg>')
const chunks=[]
const sizes=[16,24,32,48,64,128,256]
const head=Buffer.alloc(6+16*sizes.length)
head.writeUInt16LE(1,2);head.writeUInt16LE(sizes.length,4)
let pos=head.length
for(const [i,n] of sizes.entries()){
 const bytes=await sharp(Buffer.from(art),{density:550}).resize(n,n).png().toBuffer()
 if(n===256)await fs.writeFile('assets/icon.png',bytes)
 const off=6+i*16
 head[off]=head[off+1]=n%256
 head.writeUInt16LE(1,off+4);head.writeUInt16LE(32,off+6);head.writeUInt32LE(bytes.length,off+8);head.writeUInt32LE(pos,off+12)
 chunks.push(bytes);pos+=bytes.length
}
await fs.writeFile('assets/icon.ico',Buffer.concat([head,...chunks]))
