const fs=require('node:fs');
const path=require('node:path');
const {createRequire}=require('node:module');
const req=process.env.SHANHAI_NODE_MODULES?createRequire(path.join(process.env.SHANHAI_NODE_MODULES,'_resolve.cjs')):require;
const sharp=req('sharp');
const root=path.resolve(__dirname,'..','images','creatures');
async function main(){
 let frames=0,clips=0;
 for(const [creature,motions] of Object.entries(JSON.parse(fs.readFileSync(path.join(root,'manifest.json'),'utf8')))){
  const size=creature.startsWith('zheng')?384:512;
  for(const [clip,n] of Object.entries(motions)){
   const file=path.join(root,creature,clip+'.png');
   const {data,info}=await sharp(file).ensureAlpha().raw().toBuffer({resolveWithObject:true});
   if(info.width!==size*4||info.height!==size*Math.ceil(n/4))throw Error(file+': unexpected atlas geometry');
   const hashes=new Set();
   for(let f=0;f<n;f++){
    const x=(f%4)*size,y=Math.floor(f/4)*size;
    let occupied=0,hash=0;
    for(let j=0;j<size;j++)for(let i=0;i<size;i++){
     const a=data[((y+j)*info.width+x+i)*4+3];
     if(a){
      occupied++; hash=(hash+Math.imul((i+1)*(j+1),a))|0;
      if(i===0||j===0||i===size-1||j===size-1)throw Error(file+': clipped frame '+f);
     }
    }
    if(occupied<100)throw Error(file+': empty frame '+f);
    hashes.add(hash);frames++;
   }
   if(hashes.size<2)throw Error(file+': no distinct motion frames');
   clips++;
  }
 }
 console.log('SPRITE_AUDIT_PASS clips='+clips+' frames='+frames+' transparent borders=clear');
}
main().catch(e=>{console.error(e.message);process.exitCode=1});
