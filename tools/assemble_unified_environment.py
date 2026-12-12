"""Assemble reviewed painted background and VFX sources. No API calls or keys."""
from pathlib import Path
import argparse
import math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
parser.add_argument('--source',type=Path,required=True)
args=parser.parse_args()
out=root/'images/backgrounds/tanggu_painted'
out.mkdir(parents=True,exist_ok=True)
im=Image.open(args.source/'tanggu-background.png').convert('RGB').resize((1600,900),Image.Resampling.LANCZOS)
Image.fromarray(np.pad(np.asarray(im),((344,376),(640,640),(0,0)),mode='reflect')).save(out/'battlefield.png')
mist=Image.new('RGBA',(2400,300));d=ImageDraw.Draw(mist)
for x,y,rx,ry,alpha in [(200,170,450,28,28),(850,145,650,18,23),(1800,160,700,24,20)]:
    d.ellipse((x-rx,y-ry,x+rx,y+ry),fill=(180,208,197,alpha))
mist.filter(ImageFilter.GaussianBlur(24)).save(out/'mist.png')
motes=Image.new('RGBA',(1600,900));d=ImageDraw.Draw(motes)
for i in range(28):
    x=(i*307+29)%1600;y=(i*173+55)%750;r=1+(i%3==0)
    d.ellipse((x-r,y-r,x+r,y+r),fill=(232,203,132,60 if i%2 else 100))
motes.save(out/'motes.png')

vfx=root/'images/vfx/duel';vfx.mkdir(parents=True,exist_ok=True)
sheet=Image.open(args.source/'vfx-atlas.png').convert('RGB')
cells={}
for i,key in enumerate(['claw','burst','shield','wave','sunfire','fracture','spark','feather']):
    w,h=sheet.width//4,sheet.height//2
    rgb=np.array(sheet.crop((i%4*w+4,i//4*h+4,(i%4+1)*w-4,(i//4+1)*h-4))).astype(float)
    # Straight-alpha colour extraction from a black backing retains pale ink
    # without producing dark rectangular panels on the battlefield.
    alpha=np.max(rgb,axis=2)/255
    alpha=np.where(alpha<0.035,0,alpha)
    color=np.clip(rgb/np.maximum(alpha[:,:,None],.001),0,255)
    rgba=np.dstack([color,alpha*255]).astype('uint8')
    cells[key]=Image.fromarray(rgba)
for key in ['claw','burst','shield','wave','sunfire','fracture']:
    atlas=Image.new('RGBA',(1024,512))
    for f in range(8):
        t=f/7
        scale=.48+.45*math.sin(t*math.pi/2)
        size=round(242*scale)
        frame=cells[key].resize((size,size),Image.Resampling.LANCZOS)
        alpha=frame.getchannel('A').point(lambda a:round(a*(.58+.42*math.sin(min(t*1.8,1)*math.pi/2))))
        frame.putalpha(alpha)
        atlas.alpha_composite(frame,(f%4*256+(256-size)//2,f//4*256+(256-size)//2))
    atlas.save(vfx/(key+'.png'))
for name,source in [('spark','spark'),('mote','spark'),('dust','fracture'),('feather','feather')]:
    cells[source].resize((64,64),Image.Resampling.LANCZOS).save(vfx/(name+'.png'))
print('UNIFIED_ENVIRONMENT_PASS background=1 animated_sheets=6 particles=4')
