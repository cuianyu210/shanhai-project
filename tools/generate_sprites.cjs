// Project-owned vector poses -> transparent sprite sheets. No reference assets.
const fs = require('node:fs');
const path = require('node:path');
const {createRequire} = require('node:module');
const req = process.env.SHANHAI_NODE_MODULES ? createRequire(path.join(process.env.SHANHAI_NODE_MODULES, '_resolve.cjs')) : require;
const sharp = req('sharp');
const root = path.resolve(__dirname, '..');
const motions = {
 zheng:{idle:4,claw:6,horn:6,pounce:8,sweep:8,guard:6,heal:6,cry:6,watch:4,hit:3,victory:6,defeat:8},
 zheng_stage2:{idle:6,claw:8,horn:8,pounce:10,sweep:10,guard:8,heal:8,cry:8,watch:6,hit:4,victory:8,defeat:10},
 jinwu:{idle:4,idle2:4,idle3:4,pounce:8,cry:6,borrow:8,flurry:12,sunfire:12,rest:6,phase2:8,phase3:8,hit:3,defeat:10}
};
const pi=Math.PI, sin=Math.sin;
const fmt=n=>Number(n.toFixed(2));
function pathTag(d,fill,stroke='#382c26',w=2){return '<path d="'+d+'" fill="'+fill+'" stroke="'+stroke+'" stroke-width="'+w+'" stroke-linecap="round" stroke-linejoin="round"/>'}
function svg(w,content){return '<svg xmlns="http://www.w3.org/2000/svg" width="'+w+'" height="'+w+'" viewBox="0 0 '+w+' '+w+'"><defs><linearGradient id="fur" x2=".4" y2="1"><stop stop-color="#a75568"/><stop offset="1" stop-color="#2a2338"/></linearGradient><linearGradient id="wing" x2=".4" y2="1"><stop stop-color="#233344"/><stop offset=".6" stop-color="#101d30"/><stop offset="1" stop-color="#77546f"/></linearGradient><linearGradient id="gold" x2="0" y2="1"><stop stop-color="#b6f2df"/><stop offset=".6" stop-color="#e1bd87"/><stop offset="1" stop-color="#9d4d32"/></linearGradient></defs>'+content+'</svg>'}
function zheng(action,f,n,evolved=false) {
 const t=f/n, pulse=sin(pi*t), swing=sin(t*pi*2);
 const attacking=['claw','horn','pounce','sweep'].includes(action);
 const leap=action==='pounce'?pulse*(evolved?52:32):evolved&&action==='sweep'?pulse*20:0, lean=action==='horn'?pulse*(evolved?14:10):action==='hit'?-pulse*9:0;
 let fall=action==='defeat'?f/(n-1):0;
 let g='<ellipse cx="190" cy="342" rx="107" ry="13" fill="#122b2b" opacity=".28"/>';
 g+='<g transform="translate('+fmt(attacking?pulse*14:0)+' '+fmt(-leap+fall*9)+') rotate('+fmt(lean+fall*15)+' 190 300)">';
 // Five distinct serpentine tails, with fur tufts, deliberately drawn separately.
 for(let i=0;i<5;i++){
   let spread=action==='guard'?pulse*52:action==='sweep'?pulse*75:0;
   const endX=48-i*4+sin(t*pi*2+i)*(evolved?16:9)+spread, endY=(evolved?133:154)+i*(evolved?25:27)-spread*.7;
   g+=pathTag('M125 251 C '+(72-i*5)+' '+(260-i*12)+' '+(90+i*5)+' '+(125+i*24)+' '+fmt(endX)+' '+fmt(endY)+' Q '+fmt(endX-18)+' '+fmt(endY-18)+' '+fmt(endX-22)+' '+fmt(endY+5)+' Q '+fmt(endX-15)+' '+fmt(endY+32)+' '+fmt(endX+4)+' '+fmt(endY+18)+' C 105 '+(190+i*18)+' 50 273 132 273',i%2?'#402d46':'#714052','#392f28',2);
   g+=pathTag('M120 259 Q58 '+(230-i*16)+' '+fmt(endX-5)+' '+fmt(endY+7),'none','#80d4c7',2);
   if(evolved) {
     g+=pathTag('M'+fmt(endX)+' '+fmt(endY-24)+' l15 22 l-11 25 l-14 -20 Z','#15313d','#a3ffe2',2);
     g+=pathTag('M'+fmt(endX)+' '+fmt(endY-16)+' l4 17 l-3 14','none','#ff7eb2',3);
   }
 }
 // Far limbs.
 g+=pathTag('M149 249 Q132 282 142 303 L118 335 Q101 345 128 346 L151 340 L169 291 Z','#5e382e');
 g+=pathTag('M245 252 Q264 283 252 316 L271 332 Q288 342 262 345 L236 332 L225 276Z','#6d3c2f');
 let breath=action==='idle'?swing*2:0;
 g+='<g transform="translate(0 '+fmt(breath)+')">';
 g+=pathTag('M106 254 Q108 210 164 207 Q212 194 247 220 Q281 230 282 256 Q267 283 213 280 L157 284 Q121 284 106 254Z','url(#fur)','#382d2a',3);
 g+=pathTag('M135 263 Q176 250 219 264 L254 264 Q224 291 155 277Z','#bf8b92','#a76840',1);
 if(evolved) {
   // Raised shoulder crest and long ink mane alter the silhouette, not just its colour.
   g+=pathTag('M157 213L172 182L182 201L199 165L210 198L231 170L238 207L255 186L266 223L242 249L218 241L197 254L177 237Z','#182637','#c38aaf',3);
   g+=pathTag('M182 212L201 202L217 219L235 206L250 224M193 227L212 235L229 225','none','#8ef9dc',3);
 }
 // Far ear, neck, head facing right.
 g+=pathTag('M242 227 L250 174 L266 156 L281 178 Q302 176 320 193 L339 211 L329 234 Q303 249 277 237 L266 261Z','url(#fur)','#352c28',3);
 g+=pathTag('M263 180 L267 162 L278 182Z','#e2aa78');
 const bow=action==='watch'?pulse*6:action==='heal'?pulse*15:0;
 g+='<g transform="rotate('+fmt(bow)+' 280 210)">';
 g+=pathTag(evolved?'M281 184L286 142L312 82L302 147L308 182L295 175Z':'M284 183 Q280 158 294 130 Q287 158 302 183Z','url(#gold)','#62442b',2);
 if(evolved)g+=pathTag('M286 176L298 139L310 89 M278 185L264 192L281 198','none','#9cffe0',3);
 g+=pathTag('M300 204 Q313 199 321 204 Q316 215 304 213Z','#2c3026','#2c3026',1);
 g+=pathTag('M306 206 L318 204 L313 210Z','#fce1a0','#e9bf70',1);
 g+=pathTag('M320 217 L337 214 L333 224Z','#292e2a');
 g+=pathTag('M294 224 Q311 236 330 229','none','#352924',2);
 if(action==='cry')g+=pathTag('M302 228 Q317 '+fmt(236+pulse*13)+' 331 228 L326 238 L310 244Z','#331f22');
 g+=pathTag('M290 215 L304 220 M288 222 L300 225 M291 230 L302 230','none','#efbf83',1);
 g+='</g>';
 // Near legs, claw extension visibly changes silhouette.
 let ext=action==='claw'?(evolved?Math.pow(pulse,.6)*48:pulse*45):evolved&&action==='horn'?pulse*16:0;
 g+=pathTag('M151 258 Q177 276 161 306 L156 331 L175 337 Q187 347 161 348 L135 341 L141 305 L123 275Z','url(#fur)','#392c27',3);
 g+=pathTag('M236 255 Q258 268 '+fmt(255+ext)+' '+fmt(297-ext*.5)+' L'+fmt(259+ext)+' '+fmt(328-ext*.9)+' L'+fmt(280+ext)+' '+fmt(335-ext*.9)+' Q'+fmt(294+ext)+' '+fmt(346-ext*.9)+' '+fmt(266+ext)+' '+fmt(347-ext*.9)+' L'+fmt(239+ext)+' '+fmt(335-ext*.9)+' L225 289Z','url(#fur)','#392c27',3);
 g+=pathTag('M156 338 L158 345 M165 339 L168 345 M271 '+fmt(337-ext*.9)+' l3 7 M280 '+fmt(339-ext*.9)+' l3 5','none','#f7d59c',2);
 if(evolved) {
   g+=pathTag('M144 297L166 300L160 327L144 333L137 316Z','#1d3343','#99fbe1',2);
   g+=pathTag('M'+fmt(245+ext)+' '+fmt(303-ext*.8)+' l22 -2 l8 21 l-26 6 Z','#203343','#9af6db',2);
   g+=pathTag('M'+fmt(266+ext)+' '+fmt(337-ext*.9)+' l15 9 l-2 -12 M'+fmt(279+ext)+' '+fmt(337-ext*.9)+' l13 6 l-1 -10','none','#f7c3d9',3);
 }
 for(let i=0;i<15;i++){let x=135+(i%5)*23,y=224+Math.floor(i/5)*15;g+=pathTag('M'+x+' '+y+'q-7 -5 -10 2q4 8 10 3','none','#492e29',3);}
 g+=pathTag('M116 235 Q160 207 205 216 M229 230 L249 237 M253 245 L263 247','none','#e5ac6c',2);
 // Five ink-edged tails and luminous markings carry the same identity across every frame.
 for(let i=0;i<5;i++)g+=pathTag('M'+(137+i*21)+' 219 l7 9 l-10 10 l8 10','none',i%2?'#d1789c':'#83e0ce',1.5);
 g+=pathTag('M109 244l-11 -9l14 -3l-3 -10l17 4 M262 182l-9 -7l12 -4 M282 187l-4 -11l11 4','none','#141e30',3);
 g+='</g></g>';
 return svg(384,'<g transform="translate(192 342) scale(.88) translate(-192 -342)">'+g+'</g>');
}
function jinwu(action,f,n) {
 const t=f/n,pulse=sin(pi*t),wave=sin(t*pi*2);
 const open=action==='idle'?0.23:action==='rest'?.32:action==='idle2'?.58:action==='idle3'?.85:action==='defeat'?1-f/(n-1):.3+.7*pulse;
 const fall=action==='defeat'?f/(n-1):0;
 const lean=action==='pounce'?-pulse*14:action==='hit'?pulse*8:0;
 let g='<ellipse cx="258" cy="457" rx="127" ry="16" fill="#10282b" opacity=".3"/>';
 g+='<g transform="translate(0 '+fmt(wave*3+fall*20)+') rotate('+fmt(lean-fall*25)+' 256 370)">';
 // Far wing feathers.
 for(let side of [-1,1]){
  for(let i=8;i>=0;i--){
   let baseX=256+side*34, baseY=286+i*5;
   let tipX=256+side*(65+open*(135-i*6)), tipY=278-i*13-open*85+i*open*7;
   g+=pathTag('M'+baseX+' '+baseY+' Q'+fmt(256+side*(65+i*6))+' '+fmt(228-i*6)+' '+fmt(tipX)+' '+fmt(tipY)+' Q'+fmt(tipX+side*23)+' '+fmt(tipY+35)+' '+fmt(256+side*(72+i*3))+' '+fmt(366+i*4)+'Z','url(#wing)','#101e23',2.2);
   g+=pathTag('M'+fmt(baseX+side*8)+' '+(baseY+6)+' Q'+fmt(256+side*78)+' '+(270-i*4)+' '+fmt(tipX)+' '+fmt(tipY+8),'none','#b98c4c',1.4);
  }
 }
 // Tail feathers.
 for(let i=0;i<5;i++){let x=222+i*17;g+=pathTag('M'+x+' 350 Q'+(x-14)+' 411 '+(x-18)+' 433 L'+(x+8)+' 416 L'+(x+24)+' 358Z','url(#wing)','#213134',2);}
 g+=pathTag('M215 260 Q184 293 199 346 Q210 388 254 389 Q298 376 304 331 Q304 278 270 254Z','url(#wing)','#12252a',3);
 // Etched violet/jade feather edges unify the creature with ink-fantasy cards.
 for(let i=0;i<5;i++){g+=pathTag('M'+(204+i*21)+' 300l-8 20l13 10l-8 16','none',i%2?'#cf8aa7':'#78cbbf',1.4);}
 // Breast sun motif.
 g+='<ellipse cx="249" cy="323" rx="33" ry="40" fill="#ae793e" opacity=".48"/><ellipse cx="249" cy="321" rx="23" ry="30" fill="none" stroke="#f2c472" stroke-width="2"/>';
 g+=pathTag('M244 296 Q272 310 252 338 Q232 321 250 309 M218 345 Q246 362 277 345','none','#e6b86c',2);
 // Neck, beak, crown.
 g+=pathTag('M221 278 Q197 255 208 222 Q213 198 243 196 Q268 194 280 218 L274 253 L271 274Z','url(#wing)','#15272b',3);
 g+=pathTag('M213 224 L174 237 L209 246 L228 236Z','url(#gold)','#4c4032',2);
 g+=pathTag('M216 217 Q230 210 239 218 L229 226Z','#eac879','#543e2a',1);
 g+='<circle cx="226" cy="219" r="3" fill="#fff6ca"/>';
 for(let i=0;i<4;i++)g+=pathTag('M'+(240+i*8)+' 205 Q'+(250+i*9)+' '+(177-i*5)+' '+(263+i*9)+' '+(176-i*4)+' L'+(251+i*6)+' 217Z','url(#gold)','#805b36',1);
 // Three readable legs, middle foot set forward.
 for(let i=0;i<3;i++){
 let x=220+i*31,y=i===1?452:444, raise=(action==='flurry'?Math.max(0,sin(t*pi*6-i))*32:0);
 g+=pathTag('M'+x+' 373 L'+(x-3)+' '+fmt(411-raise*.3)+' L'+(x-15)+' '+fmt(y-raise)+' M'+(x-15)+' '+fmt(y-raise)+' l-18 4 M'+(x-15)+' '+fmt(y-raise)+' l0 8 M'+(x-15)+' '+fmt(y-raise)+' l16 5','none','#cfa88b',6);
 g+=pathTag('M'+(x-29)+' '+fmt(y+3-raise)+' l-7 4 M'+(x-15)+' '+fmt(y+5-raise)+' l-3 7 M'+(x-1)+' '+fmt(y+4-raise)+' l8 3','none','#f6d994',2);
 }
 g+='</g>';
 return svg(512,'<g transform="translate(256 457) scale(.88) translate(-256 -457)">'+g+'</g>');
}
function scene(name,clips,size){
 let out='[gd_scene load_steps='+Object.keys(clips).length*2+' format=3]\n';
 // load_steps is informational; Godot resolves declared resources by id.
 out=out.replace(/load_steps=\d+ /,'');
 for(const a of Object.keys(clips))out+='[ext_resource type="Texture2D" path="res://images/creatures/'+name+'/'+a+'.png" id="'+a+'"]\n';
 for(const [a,n] of Object.entries(clips)){
 let fps=a.startsWith('idle')?8:['flurry','sunfire'].includes(a)?16:12;
 let loop=a.startsWith('idle')||a==='rest';
 out+='\n[sub_resource type="Animation" id="anim_'+a+'"]\nresource_name = "'+a+'"\nlength = '+(n/fps)+'\nloop_mode = '+(loop?1:0)+'\n';
 const tracks=[['texture','[0.0]','[ExtResource("'+a+'")]'],['vframes','[0.0]','['+Math.ceil(n/4)+']'],['frame','['+Array.from({length:n},(_,i)=>fmt(i/fps)).join(', ')+']','['+Array.from({length:n},(_,i)=>i).join(', ')+']']];
 tracks.forEach((tr,i)=>{out+='tracks/'+i+'/type = "value"\ntracks/'+i+'/path = NodePath("Sprite:'+tr[0]+'")\ntracks/'+i+'/interp = 0\ntracks/'+i+'/keys = {"times": PackedFloat32Array'+tr[1].replace('[','(').replace(']',')')+', "transitions": PackedFloat32Array('+Array(tr[0]==='frame'?n:1).fill(1).join(', ')+'), "update": 1, "values": '+tr[2]+'}\n';});
 }
 out+='\n[sub_resource type="AnimationLibrary" id="library"]\n_data = {\n'+Object.keys(clips).map(a=>'"'+a+'": SubResource("anim_'+a+'")').join(',\n')+'\n}\n';
 out+='\n[node name="'+name+'" type="Node2D"]\n[node name="Sprite" type="Sprite2D" parent="."]\ntexture = ExtResource("idle")\nhframes = 4\nvframes = 1\ncentered = false\noffset = Vector2('+(-size/2)+', '+(-Math.round(size*.89))+')\n';
 out+='[node name="Animator" type="AnimationPlayer" parent="."]\nlibraries = {&"": SubResource("library")}\nautoplay = "idle"\n';
 return out;
}
async function main(){
 for(const [name,clips] of Object.entries(motions)){
   if(process.argv.includes('--stage2-only') && name!=='zheng_stage2')continue;
   const size=name.startsWith('zheng')?384:512, render=name==='zheng_stage2'?(a,f,n)=>zheng(a,f,n,true):name==='zheng'?zheng:jinwu;
   const dir=path.join(root,'images/creatures',name);fs.mkdirSync(dir,{recursive:true});
   for(const [action,n] of Object.entries(clips)){
     const overlays=[];
     for(let f=0;f<n;f++){
       const data=Buffer.from(render(action,f,n));
       if(f===0)fs.writeFileSync(path.join(dir,action+'.svg'),data);
       overlays.push({input:await sharp(data).png().toBuffer(),left:(f%4)*size,top:Math.floor(f/4)*size});
     }
     await sharp({create:{width:size*4,height:size*Math.ceil(n/4),channels:4,background:'#00000000'}}).composite(overlays).png().toFile(path.join(dir,action+'.png'));
   }
   fs.mkdirSync(path.join(root,'scenes/creatures'),{recursive:true});
   if(process.argv.includes('--write-scenes')) fs.writeFileSync(path.join(root,'scenes/creatures',name+'.tscn'),scene(name,clips,size));
 }
 if(process.argv.includes('--stage2-only')){
   fs.writeFileSync(path.join(root,'images/creatures/manifest.json'),JSON.stringify(motions,null,2));
   console.log('Generated evolved Zheng: 12 independent animation sheets.');return;
 }
 const dir=path.join(root,'images/vfx');fs.mkdirSync(dir,{recursive:true});
 for(const [name,color] of [['spark','#f5cd79'],['mote','#9bd7ac'],['dust','#bba37a'],['feather','#d4aa64']]){
  let d=name==='feather'?pathTag('M6 55Q-2 16 45 4Q62 37 6 55Z',color,'none',0):pathTag('M29 4L36 22L59 31L37 38L30 61L21 38L3 30L23 23Z',color,'none',0);
  await sharp(Buffer.from(svg(64,d))).png().toFile(path.join(dir,name+'.png'));
 }
 for(const name of ['claw','burst','shield','wave','sunfire']){
   const overlays=[];
   for(let f=0;f<8;f++){
    const t=f/7, alpha=1-t*.85;
    let c='<g opacity="'+alpha+'">';
    if(name==='claw'){for(let i=0;i<3;i++)c+=pathTag('M'+(40+i*37)+' 25 Q'+(180+i*15)+' 80 '+(70+i*32)+' 227 Q'+(130+i*18)+' 120 '+(40+i*37)+' 25Z','#f5c888','#a94e38',1);}
    else if(name==='shield')c+=pathTag('M128 20Q170 61 218 60Q225 182 128 237Q32 183 38 60Q83 59 128 20Z','none','#9dcfc0',5);
    else if(name==='wave'){c+='<circle cx="128" cy="128" r="'+(15+t*104)+'" fill="none" stroke="#f6cf86" stroke-width="'+(7-t*5)+'"/>';}
    else if(name==='sunfire'){for(let i=0;i<7;i++)c+=pathTag('M'+(i*34)+' 242Q'+(i*34+60)+' '+(100-t*80)+' '+(i*34+4)+' '+(15+sin(i+t*8)*20)+'Q'+(i*34+98)+' 160 '+(i*34+40)+' 246Z',i%2?'#e9ae51':'#f5d98b','#bc6942',1);}
    else {for(let i=0;i<12;i++){const a=i*pi/6;c+=pathTag('M128 128L'+fmt(128+Math.cos(a)*(40+t*80))+' '+fmt(128+sin(a)*(40+t*80)),'none','#f7d794',5*(1-t)+1);}}
    c+='</g>';
    overlays.push({input:await sharp(Buffer.from(svg(256,c))).png().toBuffer(),left:(f%4)*256,top:Math.floor(f/4)*256});
   }
   await sharp({create:{width:1024,height:512,channels:4,background:'#00000000'}}).composite(overlays).png().toFile(path.join(dir,name+'.png'));
 }
 fs.writeFileSync(path.join(root,'images/creatures/manifest.json'),JSON.stringify(motions,null,2));
 console.log('Generated two character sets, five effect sheets and particle textures.');
}
main().catch(e=>{console.error(e);process.exitCode=1});
