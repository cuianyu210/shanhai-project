"""Assemble RelayCore sheets into local game assets. No API or credentials.

Requires Pillow and NumPy. Only writes generated scenes listed in this manifest;
never edits the hand-authored creature scenes or legacy sprite generator inputs.
"""
from pathlib import Path
import argparse
import json
import shutil
from collections import deque

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
PARSER = argparse.ArgumentParser()
PARSER.add_argument('--source', default=str(ROOT / 'output/imagegen'))
PARSER.add_argument('--write-scenes', action='store_true', help='Explicitly regenerate existing scene scaffolds')
PARSER.add_argument('--replace-baked-animations', action='store_true', help='Replace baked animation atlases with raw keys; must rebake before delivery')
PARSER.add_argument('--style-source', type=Path, help='Reviewed unified-art sheets; legacy source supplies unchanged clips')
ARGS = PARSER.parse_args()
SOURCE = Path(ARGS.source)
ASSETS = ROOT / 'images/creatures/duel'
SCENES = ROOT / 'scenes/creatures'
ASSETS.mkdir(parents=True, exist_ok=True)
if (ASSETS/'manifest.json').exists():
    existing = json.loads((ASSETS/'manifest.json').read_text(encoding='utf-8'))
    if existing.get('fps') and not ARGS.replace_baked_animations:
        PARSER.error('30fps atlases exist. Use --replace-baked-animations only when replacing the source poses, then run smooth_duel_animations.py with a fresh --source directory.')


def alpha_cut(image):
    rgba = np.array(image.convert('RGBA'))
    r, g, b = [rgba[:, :, i].astype(float) for i in range(3)]
    # New sheets use green; old approved sheets use magenta. Detect the backdrop
    # from the border, not the character, and despill only key-coloured pixels.
    border = np.concatenate([rgba[0,:,:3],rgba[-1,:,:3],rgba[:,0,:3],rgba[:,-1,:3]])
    color = np.median(border,axis=0)
    if color[1] > max(color[0],color[2]) + 60:
        excess = g-np.maximum(r,b)
        alpha=np.clip((90-excess)/65,0,1)
        rgba[:,:,3]=(rgba[:,:,3]*alpha).astype('uint8')
        spill=excess>15
        rgba[spill,1]=np.minimum(g[spill],np.maximum(r[spill],b[spill])).astype('uint8')
        warm=(r>80)&(g>r*.9)&(b<r*.65)
        rgba[warm,1]=np.minimum(rgba[warm,1],r[warm]*.86+b[warm]*.14).astype('uint8')
        rgba[alpha==0,:3]=0
        return Image.fromarray(rgba)
    # Chroma key only; never erase dark purple plumage or crimson fur.
    key = (r > 120) & (b > 100) & (g < np.minimum(r, b) * .65) & (np.minimum(r, b) - g > 75)
    rgba[key, 3] = 0
    fringe = (~key) & (r > 110) & (b > 90) & (b > g * 1.4) & (r > g * 1.5)
    rgba[fringe, 2] = np.minimum(rgba[fringe, 2], np.maximum(g[fringe]*1.15,r[fringe]*.28)).astype('uint8')
    rgba[key,:3]=0
    return Image.fromarray(rgba)


def read_row(filename, row, rows=4):
    sheet = Image.open(SOURCE / filename).convert('RGBA')
    w, h = sheet.width // 4, sheet.height // rows
    frames=[alpha_cut(sheet.crop((i*w, row*h, (i+1)*w, (row+1)*h))) for i in range(4)]
    if (Path(filename).name=='jinwu-b.png' and row==1) or (Path(filename).name=='jinwu-c.png' and row==2):
        frames=[clean_solar_frame(f) for f in frames]
    return frames


def clean_solar_frame(image):
    rgba=np.array(image)
    # Remove isolated fragments belonging to a neighbouring cell, retaining the
    # largest connected silhouette. Particle streaks are separate runtime VFX.
    mask=rgba[:,:,3]>24;visited=np.zeros(mask.shape,dtype=bool);largest=[]
    height,width=mask.shape
    for y,x in zip(*np.where(mask)):
        if visited[y,x]: continue
        queue=deque([(y,x)]);visited[y,x]=True;component=[]
        while queue:
            yy,xx=queue.popleft();component.append((yy,xx))
            for ny,nx in [(yy-1,xx),(yy+1,xx),(yy,xx-1),(yy,xx+1)]:
                if 0<=ny<height and 0<=nx<width and mask[ny,nx] and not visited[ny,nx]:
                    visited[ny,nx]=True;queue.append((ny,nx))
        if len(component)>len(largest):largest=component
    keep=np.zeros(mask.shape,dtype=bool)
    for y,x in largest:keep[y,x]=True
    # Keep antialiased edge pixels adjoining the actual body.
    from PIL import ImageFilter
    keep=np.array(Image.fromarray((keep*255).astype('uint8')).filter(ImageFilter.MaxFilter(5)))>0
    rgba[~keep,3]=0
    # Authored solar beams meet a cell edge; give only that left edge a feathered
    # exit. The bird's beak and crest begin farther inside the cell.
    feather=np.clip(np.arange(width)/40,0,1)
    rgba[:,:,3]=(rgba[:,:,3]*feather[None,:]).astype('uint8')
    return Image.fromarray(rgba)


def frames_aligned(frames, size, scale):
    boxes = [f.getbbox() for f in frames]
    if any(b is None for b in boxes):
        raise ValueError('Empty generated animation frame')
    # Every clip uses the SAME character scale. Do not enlarge a folded wing,
    # crouching animal or collapsed silhouette to fill its square.
    result = []
    for frame, box in zip(frames, boxes):
        crop = frame.crop(box)
        crop = crop.resize((round(crop.width*scale), round(crop.height*scale)), Image.Resampling.LANCZOS)
        canvas = Image.new('RGBA', (size, size))
        canvas.alpha_composite(crop, ((size-crop.width)//2, size-24-crop.height))
        result.append(canvas)
    return result


def build(creature, definitions, size, display_width):
    folder = ASSETS / creature
    folder.mkdir(exist_ok=True)
    clips = {}
    raw={clip:read_row(filename,row,rows) for clip,(filename,row,rows,_,_) in definitions.items()}
    bounds=[frame.getbbox() for frames in raw.values() for frame in frames]
    if any(b is None for b in bounds): raise ValueError(f'{creature}: empty frame')
    scale=min((size-56)/max(b[2]-b[0] for b in bounds),(size-56)/max(b[3]-b[1] for b in bounds))
    for clip, (filename, row, rows, duration, loop) in definitions.items():
        frames = frames_aligned(raw[clip], size, scale)
        # Ping-pong short loops to avoid a discontinuous jump from frame four.
        if loop:
            frames += frames[-2:0:-1]
        atlas = Image.new('RGBA', (size*4, size*((len(frames)+3)//4)))
        for i, frame in enumerate(frames):
            atlas.alpha_composite(frame, ((i%4)*size, (i//4)*size))
        atlas.save(folder / f'{clip}.png')
        clips[clip] = dict(path=f'res://images/creatures/duel/{creature}/{clip}.png',
                           size=size, columns=4, frames=len(frames), duration=duration, loop=loop,
                           foot_anchor=[size/2, size-24],source_scale=round(scale,6))
    lines = [f'[gd_scene load_steps={len(clips)*2+2} format=3]', '']
    for clip, spec in clips.items():
        lines += [f'[ext_resource type="Texture2D" path="{spec["path"]}" id="{clip}"]']
    for clip, spec in clips.items():
        count = spec['frames']
        times = ', '.join(f'{i*spec["duration"]/count:.5f}' for i in range(count))
        values = ', '.join(str(i) for i in range(count))
        lines += ['', f'[sub_resource type="Animation" id="anim_{clip}"]', f'resource_name = "{clip}"',
                  f'length = {spec["duration"]}', f'loop_mode = {1 if spec["loop"] else 0}',
                  'tracks/0/type = "value"', 'tracks/0/path = NodePath("Sprite:texture")',
                  f'tracks/0/keys = {{"times": PackedFloat32Array(0), "transitions": PackedFloat32Array(1), "update": 1, "values": [ExtResource("{clip}")]}}',
                  'tracks/1/type = "value"', 'tracks/1/path = NodePath("Sprite:frame")',
                  f'tracks/1/keys = {{"times": PackedFloat32Array({times}), "transitions": PackedFloat32Array({", ".join("1" for _ in range(count))}), "update": 1, "values": [{values}]}}',
                  'tracks/2/type = "value"', 'tracks/2/path = NodePath("Sprite:vframes")',
                  f'tracks/2/keys = {{"times": PackedFloat32Array(0), "transitions": PackedFloat32Array(1), "update": 1, "values": [{(count+3)//4}]}}']
    lines += ['', '[sub_resource type="AnimationLibrary" id="library"]', '_data = {',
              ',\n'.join(f'"{clip}": SubResource("anim_{clip}")' for clip in clips), '}',
              '', f'[node name="{creature}" type="Node2D"]',
              '', '[node name="Sprite" type="Sprite2D" parent="."]',
              f'position = Vector2(0, {-display_width*(size/2-24)/size:.5f})',
              f'scale = Vector2({display_width/size:.5f}, {display_width/size:.5f})',
              'texture = ExtResource("idle")', 'hframes = 4', f'vframes = {(clips["idle"]["frames"]+3)//4}',
              '', '[node name="Animator" type="AnimationPlayer" parent="."]', 'libraries = { "": SubResource("library") }', 'autoplay = "idle"']
    scene_path = SCENES / f'{creature}.tscn'
    if ARGS.write_scenes or not scene_path.exists():
        scene_path.write_text('\n'.join(lines)+'\n', encoding='utf-8')
    return clips


def rows(file, names, loops=()):
    return {name:(file,i,4,1.2 if name in loops else .8,name in loops) for i,name in enumerate(names)}


zheng = {}
zheng.update(rows('zheng-motion-a.png', ['idle','bite','pounce','bind'], ['idle']))
zheng.update(rows('zheng-motion-b.png', ['sweep','horn','guard','charge']))
zheng.update(rows('zheng-motion-c.png', ['cry','heal','watch','hit'], ['watch']))
zheng.update(rows('zheng-motion-d.png', ['victory','defeat','claw','exhausted']))
jinwu = {}
jinwu.update(rows('jinwu-motion-a.png', ['idle','pounce','cry','borrow'], ['idle']))
jinwu.update(rows('jinwu-motion-b.png', ['flurry','sunfire','rest','hit']))
jinwu.update(rows('jinwu-motion-c.png', ['defeat','charge','ultimate','ready']))
cub = {'idle':('zheng-cub-motion.png',0,2,1.4,True),
       'hit':('zheng-cub-motion.png',1,2,1.,False),
       'defeat':('zheng-cub-motion.png',1,2,1.,False)}
young = {}
if ARGS.style_source:
    style = ARGS.style_source.resolve()
    for filename,names,loops in [
        ('young-a',['idle','claw','horn','pounce'],['idle']),
        ('young-b',['sweep','guard','heal','cry'],[]),
        ('young-c',['watch','hit','victory','defeat'],['watch'])]:
        young.update(rows(str(style/(filename+'.png')),names,loops))
    # These are actual poses for the named actions, not a second mechanics path.
    young['charge']=young['guard']
    young['breath']=young['heal']
    for filename,names,loops in [
        ('mature-a',['idle','bite','pounce','bind'],['idle']),
        ('mature-b',['sweep','horn','guard','charge'],[]),
        ('mature-c',['cry','heal','watch','hit'],['watch'])]:
        zheng.update(rows(str(style/(filename+'.png')),names,loops))
    for filename,names,loops in [
        ('jinwu-a',['idle','pounce','cry','borrow'],['idle']),
        ('jinwu-b',['flurry','sunfire','rest','hit'],[]),
        ('jinwu-c',['defeat','charge','ultimate','ready'],[])]:
        jinwu.update(rows(str(style/(filename+'.png')),names,loops))
manifest = {'version':1,'creatures':{}}
if young:
    manifest['creatures']['zheng_young'] = build('zheng_young',young,512,345)
manifest['creatures']['zheng_duel'] = build('zheng_duel',zheng,512,420)
manifest['creatures']['jinwu_final'] = build('jinwu_final',jinwu,512,540)
manifest['creatures']['zheng_cub'] = build('zheng_cub',cub,512,180)
(ASSETS/'manifest.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
portraits = ROOT/'images/cards/duel'
portraits.mkdir(parents=True,exist_ok=True)
sheet = Image.open(ARGS.style_source/'mature-cards.png' if ARGS.style_source else SOURCE/'zheng-cards.png')
keys=['bite','press','bind','tail','gouge','roar','coil','brace','breathe','listen','recover','crouch']
for i,key in enumerate(keys):
    w,h=sheet.width//4,sheet.height//3
    sheet.crop(((i%4)*w+4,(i//4)*h+4,(i%4+1)*w-4,(i//4+1)*h-4)).save(portraits/f'{key}.png')
if ARGS.style_source:
    folder=portraits/'stage1'
    folder.mkdir(exist_ok=True)
    sheet=Image.open(ARGS.style_source/'young-cards.png')
    first_keys=['red_claw','horn_charge','stone_rend','five_tail_sweep','tail_guard','five_tail_wall','wound_lick','fierce_claw','stone_cry','find_opening','trail_pounce','read_wind','gather','burn','hidden_claw','coiled']
    w,h=sheet.width//4,sheet.height//4
    for i,key in enumerate(first_keys):
        sheet.crop(((i%4)*w+4,(i//4)*h+4,(i%4+1)*w-4,(i//4+1)*h-4)).save(folder/f'{key}.png')
references=ASSETS/'references'
references.mkdir(exist_ok=True)
for name in ['zheng-mature-reference.png','jinwu-final-three-legs.png','zheng-cub-reference.png']:
    shutil.copy2(SOURCE/name,references/name)
if ARGS.style_source:
    shutil.copy2(ARGS.style_source/'zheng-young-reference.png',references/'zheng-young-reference.png')
# Rebuild portraits from the current action-symbol vocabulary after sheet assembly.
import runpy
runpy.run_path(str(ROOT/'tools/generate_symbolic_cards.py'), run_name='__main__')
print('DUEL_ART_ASSEMBLED',sum(len(c) for c in manifest['creatures'].values()),'clips',len(keys),'portraits')
