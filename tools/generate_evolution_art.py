"""Editable second-stage move illustrations; no external/reference assets."""
from pathlib import Path
import math

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "images/cards/portraits/stage2"
OUT.mkdir(parents=True, exist_ok=True)

def stroke(d, color="#96f9df", width=3, fill="none"):
    return f'<path d="{d}" stroke="{color}" stroke-width="{width}" fill="{fill}" stroke-linecap="round" stroke-linejoin="round"/>'

def ring(x, y, r, color="#91ead7"):
    return f'<circle cx="{x}" cy="{y}" r="{r}" stroke="{color}" stroke-width="2" fill="none"/>'

def claw():
    return ''.join(stroke(f'M{75+i*40} 26 Q{208+i*10} 59 {88+i*40} 181 L{119+i*38} 124 Q{171+i*22} 66 {75+i*40} 26', '#ffc0d3', 2, '#a74772') for i in range(3))

def tails():
    return ''.join(stroke(f'M136 177 Q{10+i*57} 99 {25+i*51} {32+(i%2)*16} l12 14 l-11 23 Q{84+i*24} 128 136 177', '#9ef6df', 3, '#254151') for i in range(5))

def shield():
    return stroke('M130 18 216 55 205 132 130 186 55 132 44 55Z', '#f5e4bd', 3, '#172a40')+stroke('M130 32 192 64 185 121 130 164 75 121 68 64Z', '#86ffe0', 4)+stroke('M130 57 144 91 175 104 144 119 130 148 116 119 86 104 116 91Z', '#ffd0e2', 2, '#9b507b')

art = {
    0: claw()+stroke('M31 170 80 147 115 159 147 135 196 144 238 107','#9affe5',4),
    1: stroke('M40 173 100 137 196 16 183 88 225 62 187 136 125 181Z','#fde7be',3,'#c17a93')+stroke('M68 169 176 63 158 112 198 88','#96ffe3',4),
    2: claw()+stroke('M22 163 65 134 92 170 127 140 159 178 205 131 242 155 M66 135 75 109 M205 131 222 99','#a2ffe6',5),
    3: tails()+stroke('M17 136 Q131 9 246 133 M23 153 Q130 43 239 150','#f2adc9',4),
    4: shield()+stroke('M21 103 36 84 34 126 M239 103 224 84 226 126','#96ffe3',4),
    5: tails()+shield(),
    6: ring(130,101,71)+ring(130,101,61,'#f4b1cf')+stroke('M130 166 Q64 118 103 55 Q143 69 130 121 Q136 52 181 38 Q207 107 130 166Z','#a2f8de',3,'#286268')+stroke('M130 158V74 M130 126 99 98 M131 111 173 73','#f3e0b5',3),
    7: shield()+claw(),
    8: ''.join(ring(130,103,r,'#f2b2d0' if i%2 else '#9affe0') for i,r in enumerate([24,42,60,78]))+stroke('M25 69 52 94 33 124 M235 69 208 94 227 124 M92 23 110 44 147 41 168 18','#f6deb1',5),
    14: claw()+stroke('M20 135 130 187 241 135 M27 155 130 198 233 155 M42 116 130 161 218 116','#9affe0',4),
    15: shield()+stroke('M90 91 130 62 170 91V132H90Z M102 91V76 Q130 43 158 76V91','#a4ffe4',4),
}
for kind, motif in art.items():
    rays=''.join(stroke(f'M130 108 L{130+135*math.cos(i*math.pi/6):.1f} {108+103*math.sin(i*math.pi/6):.1f}','#355566',2) for i in range(12))
    svg=f'<svg xmlns="http://www.w3.org/2000/svg" width="260" height="200" viewBox="0 0 260 200"><defs><radialGradient id="glow"><stop stop-color="#40475e"/><stop offset="1" stop-color="#0b1728"/></radialGradient></defs><rect width="260" height="200" fill="url(#glow)"/>{rays}<path d="M0 144 48 178 93 151 136 182 181 153 260 172V200H0Z" fill="#0d1b2c"/>{motif}<path d="M7 32V7H35M225 7H253V32M7 170V193H34M227 193H253V170" stroke="#edbad6" stroke-width="3" fill="none"/></svg>'
    (OUT/f'{kind}.svg').write_text(svg,encoding='utf-8')
print(f'EVOLUTION_ART_READY portraits={len(art)}')

# Apply the shared current portrait vocabulary after legacy bootstrap art.
import runpy
runpy.run_path(str(ROOT/'tools/generate_symbolic_cards.py'), run_name='__main__')
