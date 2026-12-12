"""Project-owned editable ink/fantasy card art. No external assets or runtime dependencies."""
from pathlib import Path
import math

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'images/cards/portraits'
OUT.mkdir(parents=True,exist_ok=True)

def path(d,stroke='#e9b784',width=4,fill='none'):
    return f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>'
def circle(x,y,r,color='#74dccf',width=2):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{color}" stroke-width="{width}"/>'
def claws():
    return ''.join(path(f'M{65+i*45} 28 Q{155+i*30} 65 {75+i*40} 172 L{107+i*40} 127 Q{161+i*20} 64 {65+i*45} 28', '#ee937c',2,'#ae4e61') for i in range(3))
def horn():
    return path('M55 160 Q132 126 212 28 Q183 143 118 173Z','#e6cd9c',3,'#c57583')+path('M77 160L207 33','#73eee0',3)
def tails():
    return ''.join(path(f'M135 172 Q{20+i*48} 120 {25+i*52} {36+(i%2)*22} Q{80+i*25} 82 135 172','#7ae4d8',4) for i in range(5))
def shield():
    return path('M130 26L205 57L196 129L130 176L64 129L55 57Z','#7ce9d8',4,'#182c39')+path('M130 40L180 65L175 116L130 151L84 116L80 65Z','#ebc896',2)
def orb():
    return circle(130,100,50)+circle(130,100,37,'#e6bb88',3)+path('M133 48L104 106H138L119 154L162 87H129Z','#f2d1a4',3,'#ba597a')
def cards():
    return path('M57 48L112 31L146 143L91 159Z','#e7bb8c',3,'#182e37')+path('M104 34H168V157H104Z','#84e0d1',3,'#203642')+path('M151 39L211 57L177 170L119 152Z','#dd85a0',3,'#182e37')
art=[claws(),horn(),claws()+path('M40 155L95 143L118 166L152 139L205 155','#77e8d9',5),tails(),shield(),shield()+tails(),
     circle(130,100,65)+path('M114 60H146V85H171V117H146V142H114V117H89V85H114Z','#8be4cf',3,'#347b76'),
     claws()+circle(130,98,72,'#9ee4cf'),
     ''.join(circle(130,100,r,'#db93af' if r%2 else '#95dacb',3) for r in [24,43,62,81]),
     path('M25 100Q130 4 235 100Q130 195 25 100Z','#8aebdc',4)+circle(130,100,30,'#f5ce96',3),
     path('M25 150L80 120L120 135L185 55L229 45M177 45H228V94','#77e9da',7),
     cards()+path('M20 117Q75 53 129 84Q185 123 240 48','#edf0d9',4),
     orb(),cards()+path('M110 176Q52 132 111 83L104 117L145 60Q145 112 177 139L149 176Z','#f6bd87',3,'#9f4f68'),
     claws()+path('M50 149L130 183L217 139M50 136L130 170L217 126','#84e9db',4),
     shield()+path('M99 79H163V127H99ZM110 78V62Q131 40 151 62V78','#e9ba8f',3)]
for i,motif in enumerate(art):
    speck=''.join(f'<circle cx="{(j*71+i*31)%260}" cy="{(j*43+i*17)%200}" r="{1+j%3}" fill="#7bd7c9" opacity=".12"/>' for j in range(34))
    streak=''.join(path(f'M{-20+j*51} 202L{65+j*51} -5','#526b77',1) for j in range(6))
    svg=f'<svg xmlns="http://www.w3.org/2000/svg" width="260" height="200" viewBox="0 0 260 200"><defs><radialGradient id="g"><stop stop-color="#355360"/><stop offset="1" stop-color="#111b29"/></radialGradient></defs><rect width="260" height="200" fill="url(#g)"/>{streak}{speck}<path d="M0 168Q53 143 98 172T260 160V200H0Z" fill="#0c1723"/>{motif}<path d="M8 19V8H34M226 8H252V32M8 171V192H33M231 192H252V172" fill="none" stroke="#c99f7e" stroke-width="2"/></svg>'
    (OUT/f'{i}.svg').write_text(svg,encoding='utf-8')

skin=ROOT/'images/cards/default'
(skin/'highlight.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" width="324" height="446"><path d="M10 52V10H65M259 10H314V52M10 391V436H65M259 436H314V391" stroke="#8cf8e0" stroke-width="6" fill="none"/><path d="M274 410L284 421L306 395" stroke="#f4d09a" stroke-width="6" fill="none"/></svg>',encoding='utf-8')
# A quiet ink wash behind the combatants makes the stage coherent without hiding the landscape.
wash=ROOT/'images/backgrounds/tanggu/ink_wash.svg'
wash.write_text('''<svg xmlns="http://www.w3.org/2000/svg" width="2880" height="1620" viewBox="-640 -360 2880 1620"><defs><linearGradient id="wash" x2="0" y2="1"><stop stop-color="#111c32" stop-opacity=".2"/><stop offset=".55" stop-color="#15283a" stop-opacity=".12"/><stop offset="1" stop-color="#0e1728" stop-opacity=".65"/></linearGradient></defs><rect x="-640" y="-360" width="2880" height="1620" fill="url(#wash)"/><path d="M-640 661Q290 632 590 657T2240 647M-640 669Q400 650 830 666T2240 659" fill="none" stroke="#83c8bd" stroke-opacity=".28" stroke-width="3"/><path d="M-640 697Q300 652 500 692T980 676T2240 697L2240 1260H-640Z" fill="#101b2c" opacity=".33"/></svg>''',encoding='utf-8')
print('INK_ART_READY portraits=16 skins=3 stage_wash=1')

# Current frame style lives in one shared generator.
import runpy
runpy.run_path(str(ROOT/'tools/generate_card_skin.py'), run_name='__main__')

# Keep bootstrap runs aligned with the current symbolic portrait set.
runpy.run_path(str(ROOT/'tools/generate_symbolic_cards.py'), run_name='__main__')
