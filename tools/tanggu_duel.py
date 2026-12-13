'''Mountain duel: one entrance, then a 56-bar cyclic performance. All positions in eighths.'''
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np
import soundfile as sf

from score_tanggu import (Score, PPQ, vlq, RATE, THEME, BRIDGE, VOICINGS,
                          hits, sing, KICK, RIM, SNARE, HAT, OPEN, TOM, FLOOR, CRASH)
from tanggu_mix import Sampler
from tanggu_stage import PAD, mix, master
from scipy import signal
import pyloudnorm as pyln

AXE, SUB, GONG, THUNDER, HORN = 7, 8, 10, 11, 13
MARKS = {'Aftershock': 0, 'Standoff': 11.52, 'Jinwu': 26.88, 'Breath': 49.92,
         'Clash': 65.28, 'Zheng': 88.32, 'Return': 103.68, 'Loop': 119.04}


class Duel(Score):
    def __init__(self):
        super().__init__('wind')
        self.pad_notes = {}
        self.bends = {}
        self.meter = None
        for ch, patch in [(AXE, 30), (SUB, 38), (GONG, 14), (THUNDER, 116), (PAD, 89), (HORN, 60)]:
            self.event(0, 0, bytes((0xc0 | ch, patch)))
        self.event(0, 0, b'\xff\x59\x02\xff\x01')  # D minor

    def bar(self, size=8):
        if self.meter != size:
            beats, power = (4, 2) if size == 8 else (size, 3)
            self.event(self.tick, 0, bytes((255, 88, 4, beats, power, 24, 8)))
            self.meter = size
        self.tick += size*PPQ//2

    def sustain(self, pitches, size, power, offset=0):
        # One polyphonic pad. Hold common tones across changes without retriggering.
        first = self.tick + round(offset*PPQ/2)
        last = self.tick + round(size*PPQ/2)
        for pitch in sorted(set(pitches)):
            runs = self.pad_notes.setdefault(pitch, [])
            if runs and runs[-1][1] == first:
                runs[-1][1] = last
            else:
                runs.append([first, last, power])

    def finish_pad(self):
        for pitch, runs in self.pad_notes.items():
            for start, end, power in runs:
                self.note(PAD, pitch, (start-self.tick)*2/PPQ, (end-start)*2/PPQ, power)

    def write(self, path):
        # Export only the active parts, in General MIDI channel order.
        parts = {0:'Zither', 1:'Dizi', 5:'Bowed lead', AXE:'Jinwu', SUB:'Synth bass',
                 9:'Kit', GONG:'Gong', THUNDER:'Impact', PAD:'Warm pad', HORN:'Horn'}
        names = ['Map', *parts.values()]
        index = {ch: i for i,ch in enumerate(parts, 1)}
        tracks = [[] for _ in names]
        for tick, order, data in self.events:
            ch = data[0] & 15
            if data[0] != 255 and ch not in index:
                assert data[0] >> 4 not in (8, 9), 'Unmapped MIDI part'
                continue
            if ch == SUB and data[0] >> 4 in (8,9) and data[1] >= 40:
                data = bytes((data[0], data[1]-12, data[2]))
            tracks[0 if data[0] == 255 else index[ch]].append((tick,order,data))
        out = bytearray(b'MThd\x00\x00\x00\x06\x00\x01')
        out.extend(len(names).to_bytes(2,'big')+PPQ.to_bytes(2,'big'))
        for name, events in zip(names,tracks,strict=True):
            track = bytearray(b'\x00\xff\x03'+vlq(len(name))+name.encode('ascii'))
            # Shorten gates, not samples: MIDI note-offs cannot kill a later stroke.
            timed = sorted(events)
            onsets = {}
            for tick,order,data in timed:
                if data[0] >> 4 == 9:
                    onsets.setdefault(data[1],[]).append(tick)
            fixed = []
            for tick,order,data in timed:
                if data[0] >> 4 == 8:
                    queue = onsets[data[1]]
                    queue.pop(0)
                    if queue:
                        tick = min(tick,queue[0])
                fixed.append((tick,order,data))
            prev = 0
            for tick,_,data in sorted(fixed):
                track.extend(vlq(tick-prev)+data)
                prev = tick
            track.extend(vlq(self.tick-prev)+b'\xff\x2f\x00')
            out.extend(b'MTrk'+len(track).to_bytes(4,'big')+track)
        path.write_bytes(out)

    def guitar(self, pitch, at, length, power, slide=0):
        self.note(AXE, pitch, at, length, power)
        tick = self.tick + round(at*PPQ/2)
        if slide:
            self.bends[self.notes[-1][2]] = slide
            for j in range(13):
                value = int(8192+4095*slide*(1-j/12)**2)
                self.event(tick+j*6, 1, bytes((0xe0 | AXE, value & 127, value >> 7)))
        # MIDI listeners get the fifth and octave; the amp renders these strings together.
        for interval in (7, 12):
            self.event(tick, 2, bytes((0x90 | AXE, pitch+interval, power-10)))
            self.event(tick+round(length*PPQ/2), 1, bytes((0x80 | AXE, pitch+interval, 0)))


def approach(s):
    # Common four-bar runway, from 3.84 to 11.52. No melodic pickup before A.
    for i, root in enumerate((38, 38, 34, 33)):
        s.note(SUB, root, 0, (6.5, 4, 6, 3.83)[i], 57+i*4)
        if i == 0:
            s.guitar(38, 1.5, 4.4, 46, -2)
            hits(s, FLOOR, [(0, 63), (4.5, 52), (6, 64)])
        elif i == 1:
            s.guitar(38, .5, .53, 55)
            s.guitar(38, 1.5, .46, 60)
            s.guitar(38, 3, 2.55, 64, 1)
            hits(s, KICK, [(.5, 63), (3, 67)])
            hits(s, TOM, [(5.5, 59), (6.5, 68)])
        elif i == 2:
            hits(s, KICK, [(0, 69), (3.5, 63), (5, 70)])
            hits(s, HAT, [(0, 49), (2, 42), (3.5, 50), (5, 56), (6, 42)])
            hits(s, SNARE, [(4.02, 67)])
            s.guitar(34, 0, 3.4, 67)
            s.guitar(34, 5, .64, 64)
        else:
            # Resolve before the boundary. Horn C#4 -> D4, A1 -> D2 below it.
            # Keep the D minor voicing separate from the next bar's pad so its
            # release is identical on the first pass and every subsequent one.
            s.note(HORN, 61, 0, 3.78, 66)
            s.note(HORN, 62, 4, 4, 74)
            s.note(SUB, 38, 4, 4, 75)
            for pitch in (50, 53, 57):
                s.note(PAD, pitch, 4, 4, 61)
            hits(s, KICK, [(0, 71), (4, 74)])
            hits(s, SNARE, [(2, 68)])
            hits(s, TOM, [(2.75, 61), (3.42, 65)])
            hits(s, FLOOR, [(4, 72)])
        s.bar()


def pad(s, chord, size, power):
    bass, low, high = VOICINGS[chord]
    s.sustain((bass+12, low, high), size, power)


def groove(s, size, i, kicks, power, *, half=False, fill=False, crash=False):
    hits(s, KICK, [(at, power+(2, -8, -3, -6, -4, -9)[j%6]) for j, at in enumerate(kicks)])
    if crash:
        hits(s, CRASH, [(0, min(78, power-8))])
    back = (4,) if half else (2, 6 if size == 8 else size-2)
    if fill:
        back = back[:1]
    for j, at in enumerate(back):
        hits(s, SNARE, [(at+(.025 if (j+i)%3 else -.035), power-3+3*j)])
    if i%3 == 1 and not fill:
        hits(s, SNARE, [(3.46 if not half else 2.52, 41)])
    for j in range(size-3 if fill else size):
        if (crash and j == 0) or (half and j in (1, 5)) or (i%3 == 2 and j == 4):
            continue
        if j == size-1 and i%3 == 1:
            hits(s, OPEN, [(j, 55)])
        else:
            hits(s, HAT, [(j + (.018 if j%2 else 0), (59, 41, 51, 45, 56, 40, 54, 43, 50)[j]+(power-72)//3)])
    if fill:
        at = size-3
        hits(s, TOM, [(at, power-13), (at+2/3, power-19)])
        hits(s, FLOOR, [(at+4/3, power-6), (at+2.5, power-12)])


def answer(s, bar, plucks, calls):
    # Positions and lengths in eighths; the horn can tie over a change of bass.
    for ch, line in ((0, plucks), (HORN, calls)):
        for at, pitch, length, power in line.get(bar, ()):
            s.note(ch, pitch, at, length, power)


def lead(s, ch, phrase, i, meters, level, pause):
    if i%2 == 0:
        bars = [(meters[k], phrase[k][1]) for k in (i, i+1)]
        sing(s, ch, bars, [level, level-2], pause)


def theme(s, wounded=False):
    meters = (8,)*8
    for i, (chord, _) in enumerate(THEME):
        if not wounded:
            lead(s, 1, THEME, i, meters, (65,0,62,0,69,0,65,0)[i], (.8,1.6,.75,1.45)[i//2])
        elif i == 0:
            low = [(8, [(at, pitch-12) for at, pitch in notes]) for _, notes in THEME[:2]]
            sing(s, 5, low, [69, 63], 1.1)
        elif i == 4:
            # Hold A through the breath swell; move to Bb only on the next chord.
            lead(s, 1, THEME, i, meters, 67, .6)
        elif i == 6:
            lead(s, 1, THEME, i, meters, 61, 2.1)
        if wounded:
            answer(s, i, {
                1: [(6.65, 69, 1.85, 62)],
                2: [(1.8, 65, 1.65, 66), (4.6, 62, 3, 62)],
                3: [(4.8, 64, 1.5, 55), (6.8, 69, 1.15, 59)],
                7: [(6.7, 62, 2.1, 59)]}, {
                2: [(.05, 53, 6.7, 60)], 3: [(.05, 52, 5.15, 55)]})
        else:
            answer(s, i, {
                0: [(5.25, 62, 1.9, 62), (6.88, 65, 2.2, 58)],
                2: [(5.42, 65, 1.5, 59), (7.1, 62, 2.1, 65)],
                3: [(6.15, 64, 1.35, 58), (6.88, 69, 1.9, 63)],
                4: [(6.15, 57, 2.4, 60)], 6: [(1.25, 64, 2, 58)],
                7: [(6.58, 69, 1.25, 56), (6.95, 74, 1.5, 62)]}, {
                1: [(.55, 57, 5.1, 58)], 5: [(.1, 55, 10.1, 62)],
                6: [(2.8, 52, 4.6, 58)]})
        power = (61, 57, 60, 58, 64, 62, 65, 57)[i] - 3*wounded
        pad(s, chord, 8, power)
        root = VOICINGS[chord][0]
        s.note(SUB, root, 0, 4.5, power+4)
        if i != 7:
            s.note(SUB, root, 5, 2.45, power-5)
        if i in (1,5) and not wounded:
            s.guitar(root, 6, .48, 58)
            s.guitar(root, 7, .5, 64)
        if wounded and i >= 4:
            hits(s, KICK, [(0, 68), (4.5, 61)])
            hits(s, RIM, [(3, 56)])
            hits(s, HAT, [(1, 43), (5, 49)])
        else:
            kicks = ((0, 3.5, 5), (0, 1.5, 4.5), (.5, 3, 5.5), (0, 3, 4.5, 7))[i%4]
            groove(s, 8, i, kicks, power+10, half=True, fill=i==7, crash=i==0 and not wounded)
        s.bar()


# Low two-stab cell answered by a sliding fifth; uneven rests are part of the riff.
RIFFS = (
    ((0,.52), (1,.43), (2.5,2.25), (5.5,.52), (7,.68)),
    ((0,1.4), (2.5,.46), (3.5,.42), (5,2.2)),
    ((.5,.6), (2,1.6), (4.5,.43), (5.5,.48)),
    ((0,2.4), (3.5,.5), (5,1.35), (7.5,.42)),
    ((0,.55), (1,.5), (2.5,3.4)),
    ((0,1.5), (2,.48), (3.5,.44), (4.5,.51), (6,1.68)),
    ((0,.55), (2/3,.49), (4/3,.46), (3,2.7)),
    ((0,2.94), (4.5,.49), (5.5,.49), (7,1.6)),
)


def fight(s, crest):
    chords = (('Dm','Dm/C','Bb','A5','Gm','Bb','V7','V7','Dm','Gm/Bb','V7','i') if crest else
              ('Dm','Dm','Bb','Gm','Dm','Dm/C','Bb','A5','Dm','Bb','Gm','C7'))
    sizes = (8,8,8,8,7,9,8,8,8,8,7,9)
    sequence = (4, 2, 1, 0, 6, 7, 5, 3, 0, 1, 2, 7) if crest else (0, 1, 2, 4, 0, 3, 6, 1, 5, 4, 2, 7)
    for i, (chord, size, index) in enumerate(zip(chords, sizes, sequence, strict=True)):
        solo = crest and i in (0,1,2,3,8,9,10,11)
        power = (81 if crest else 75) + (2,-4,1,0,-2,3,-3,2,2,-1,1,-4)[i]
        root = VOICINGS[chord][0]
        fifth = {'Dm/C':36, 'Gm/Bb':43, 'C7':36}.get(chord,root)
        riff = [(t,min(d,size-t-.12)) for t,d in RIFFS[index] if t < size-.35]
        if i == 11:
            riff = [(0, 3.55), (5, .5), (6, .44)] if not crest else [(0, 4.95)]
        if not crest and i == 7:
            riff = [(0, 1.75), (3.5, .45)]
        # Anticipate the next chord by a sixteenth, sustaining across the bar.
        # The whole rhythm section follows the change rather than double-hitting 1.
        if i in (3, 7):
            riff = [(at, min(d, size-.65-at)) for at,d in riff if at < size-.95]
        if i in (4, 8):
            riff[0] = (-.5, riff[0][1]+.5)
        for j,(at, length) in enumerate(riff):
            v = power + (5 if length>1 else -2) - (13 if solo else 0)
            if not (solo and j%2 == 1):
                slide = (-2 if i%2 else 1) if length >= 1.9 else 0
                s.guitar(fifth, at, length, v, slide)
            if j == 0 or length > 1 or j%2 == 0:
                s.note(SUB, root, at, min(length+.2, size-at-.04), power-3)
        pad(s, chord, size, power-10)
        kicks = [x[0] for x in riff if x[0] < size-1 or i%2 == 0]
        if crest and i in (3, 9):
            kicks = sorted(set([k for k in kicks if k < 5] + [5, 5.5, 6, 6.5]))
        groove(s, size, i, kicks, power, half=i in (4,5,7,11), fill=i in (3,7,11), crash=i in (0, 8))
        if i in (0, 8):
            s.note(GONG, 48, 0, 8, 66 if not crest else 76)
        if crest:
            answer(s, i, {
                1: [(6.62, 69, 1.8, 68)], 3: [(6.65, 64, 1.1, 72)],
                5: [(3.6, 62, 1.15, 69), (4.3, 65, 1.25, 71), (5.3, 70, 2.6, 75)],
                7: [(2.45, 76, 2.7, 69), (5.96, 73, 1.6, 68)],
                11: [(5.1, 69, 1.3, 61), (5.65, 74, 2.6, 67)]}, {
                0: [(1, 50, 8.8, 68)], 2: [(.15, 53, 7.35, 71)], 3: [(0, 52, 5.8, 70)],
                4: [(.05, 55, 6.55, 76)], 5: [(.1, 58, 7.8, 79)],
                6: [(0, 57, 10.3, 76)], 7: [(2.85, 52, 4.15, 69)],
                10: [(.3, 45, 6.2, 65)], 11: [(0, 50, 6.6, 67)]})
        else:
            answer(s, i, {
                4: [(4.95, 69, 2.1, 67)], 5: [(1.3, 65, 2.8, 61)],
                7: [(4.9, 64, 1.6, 65), (6.3, 69, 1.6, 69)],
                11: [(6.86, 70, 1.75, 60)]}, {
                1: [(1.65, 50, 9.6, 68)], 2: [(4.35, 53, 3.3, 70)],
                3: [(0, 55, 5.6, 69)], 6: [(.42, 46, 6.9, 73)],
                7: [(.12, 45, 4.1, 70)], 10: [(1.1, 55, 8.1, 67)],
                11: [(2.9, 52, 4.75, 61)]})
        if crest and i in (0, 2):
            lead(s, 1, THEME, i, sizes, 73, .66 if i==0 else 1.4)
        if crest and i in (8, 10):
            lead(s, 5, THEME, i-4, sizes[4:], 80, .56 if i==8 else 1.85)
        if not crest and i == 8:
            sing(s, 5, [(8,[(0,62),(3,65),(4.5,67),(5,69)]), (8,[(0,70),(3,65),(5,62)])], [68,64], 1.4)
        s.bar(size)


def breath(s):
    meters = (8,)*8
    for i, (chord, _) in enumerate(BRIDGE):
        pad(s, chord, 8, 51+i)
        s.note(SUB, VOICINGS[chord][0], 0, 6, 54+i)
        if i in (2,4):
            lead(s, 1, BRIDGE, i, meters, 55+i, 1.35)
        if i == 6:
            # A 4-3 suspension (D to C#) holds the last breath over the dominant.
            sing(s, 1, [(8, [(.5,81),(4.5,79)]),
                        (8, [(0,76),(3,74),(6.35,73)])], [60,65], 0)
        answer(s, i, {
            0: [(3.25, 60, 2.4, 59), (6.8, 65, 2.25, 55)],
            3: [(6.18, 60, 1.84, 57), (7.28, 65, 1.73, 53)],
            5: [(6.2, 62, 2.5, 57)]}, {
            0: [(.1, 53, 7.25, 54)], 1: [(.1, 52, 3.7, 51)],
            6: [(1.9, 45, 8.1, 59)]})
        if i == 1:
            s.note(0, 67, 2, 2, 59)
            s.note(0, 72, 5.5, 1.45, 52)
        if i%2 == 0:
            hits(s, FLOOR, [(0, 57),(5.5, 49)])
        if i >= 4:
            hits(s, KICK, [(0,60), (4.5,56)])
            hits(s, RIM, [(4, 57)])
        if i == 7:
            s.guitar(33, 3, 4.3, 62, -2)
            hits(s, TOM, [(5,60), (5+2/3,65)])
            hits(s, FLOOR, [(6+1/3,71), (7.5,77)])
        s.bar()


def compose():
    s = Duel()
    s.mark('Aftershock')
    s.note(THUNDER, 38, 0, 11, 90)
    s.note(GONG, 48, .04, 12, 78)
    s.note(SUB, 38, .3, 12, 56)
    s.bar()
    hits(s, FLOOR, [(2,60), (6.5,55)])
    s.guitar(38, 3, 4.5, 48, -2)
    s.bar()
    approach(s)
    s.mark('Standoff')
    theme(s)
    s.mark('Jinwu')
    fight(s, False)
    s.mark('Breath')
    breath(s)
    s.mark('Clash')
    fight(s, True)
    s.mark('Zheng')
    theme(s, True)
    s.mark('Return')
    for i, chord in enumerate(('Dm','Dm/C','Bb','A5')):
        pad(s, chord, 8, 56-i*2)
        s.note(SUB, VOICINGS[chord][0], 0, 5.8, 59-i)
        if i==0:
            s.note(GONG, 48, 0, 10, 57)
            s.note(THUNDER, 38, 0, 9, 57)
        if i==1:
            s.guitar(36, 1, .45, 49)
            s.guitar(36, 2, .45, 52)
            s.guitar(36, 3.5, 2.7, 59, -2)
        hits(s, FLOOR, [(0, 61-i*2), (4.5, 53)])
        s.bar()
    approach(s)
    s.mark('Loop')
    s.finish_pad()
    assert s.markers == {name: round(t*RATE) for name,t in MARKS.items()}
    assert min(n[2] for n in s.notes if n[0] in (0,1,5)) == s.markers['Standoff']
    assert not any(ch in (2,3,4,6) for ch,*_ in s.notes)
    assert all(a >= 10*RATE and b-a >= round(.96*RATE) for ch,_,a,b,_ in s.notes if ch == PAD)
    return s


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ('samples','work-dir','ffmpeg'):
        cli.add_argument('--'+arg,type=Path,required=True)
    args = cli.parse_args()
    folder = args.work_dir.resolve()
    folder.mkdir(parents=True,exist_ok=True)
    s = compose()
    start, end = s.markers['Standoff'],s.markers['Loop']
    s.write(folder/'Tanggu.mid')
    sampler = Sampler(args.samples.resolve(),bamboo=True)
    buses = mix(s,sampler,folder)
    (folder/'samples.json').write_text(json.dumps(sampler.fingerprint(),indent=2),encoding='utf-8')
    audio = master(buses,start,end)
    del buses
    sf.write(folder/'continuous.wav',audio,RATE,subtype='FLOAT')
    print('Master ready',flush=True)
    export(audio,folder,s,args.ffmpeg.resolve())
    # Render a real note-off and room decay only for finite listening copies.
    # No fade or silence is baked into the game loop.
    ending = master(mix(s,sampler,None,repeat=False),start,end)
    previews(folder,start,end,ending)


def previews(folder,start,end,ending):
    x, sr = sf.read(folder/'tanggu_wind.ogg',dtype='float32')
    assert sr == RATE and len(x) == end
    # Cross over within the last held D; avoid Vorbis end padding on release.
    overlap = round(.08*RATE)
    blend = np.linspace(0,1,overlap)[:,None]
    last = x.copy()
    last[-overlap:] += (ending[end-overlap:end]-last[-overlap:])*blend
    tail = ending[end:end+3*RATE].copy()
    tail *= np.cos(np.linspace(0,np.pi/2,len(tail)))[:,None]**2
    for name, parts in [('full', (x,last[start:],tail)),
                        ('return', (x[end-16*RATE:],last[start:start+round(15.36*RATE)])),
                        ('ending', (last[end-16*RATE:],tail))]:
        clip = np.vstack(parts)
        if name != 'full':
            clip[:4800] *= np.linspace(0,1,4800)[:,None]
        if name == 'return':
            clip[-RATE:] *= np.linspace(1,0,RATE)[:,None]
        sf.write(folder/(name+'.wav'),clip,RATE,subtype='PCM_16')


def export(audio, folder, score, ffmpeg):
    start, end = score.markers['Standoff'], score.markers['Loop']
    # The return and entrance are performed separately with identical four-bar
    # pickups. Compare the recording across the actual boundary, not two copies.
    reference = audio[end-RATE:end+RATE]
    match = float(np.max(abs(reference-audio[start-RATE:start+RATE])))
    print('Uncompressed wrap max delta', match, flush=True)
    assert match < .0002, match
    master_file, ogg = folder/'tanggu_wind.flac', folder/'tanggu_wind.ogg'
    sf.write(master_file, audio[:end], RATE, subtype='PCM_24')
    subprocess.run([str(ffmpeg), '-loglevel','error','-y','-i',str(master_file),'-c:a','libvorbis',
                    '-q:a','8','-metadata','title=Tanggu - Stand at Fusang','-metadata',f'LOOPSTART={start}',
                    '-metadata',f'LOOPEND={end}',str(ogg)],check=True)
    x, sr = sf.read(ogg,dtype='float32',always_2d=True)
    assert sr==RATE and x.shape==(end,2) and np.isfinite(x).all()
    wrap = np.vstack((x[end-RATE:],x[start:start+RATE]))
    err = float(np.sqrt(np.mean((wrap-reference)**2)))
    jump = float(np.max(abs(x[-1]-x[start])))
    peak = float(20*np.log10(np.max(abs(signal.resample_poly(x,4,1,axis=0)))))
    lufs = float(pyln.Meter(RATE).integrated_loudness(x))
    levels = {key:round(float(10*np.log10(np.mean(x[a:b]**2))),2)
              for (key,a),b in zip(score.markers.items(),list(score.markers.values())[1:])}
    info = dict(arrangement='wind', bpm=125, marker_seconds=MARKS, loop_start_sample=start,
                loop_end_sample=end, sample_rate=RATE, section_rms_dbfs=levels, true_peak_dbtp=peak,
                integrated_lufs=lufs, boundary_jump=jump, wrap_reference_rms_error=err,
                pcm_wrap_max_delta=match, runtime_music_sha256=hashlib.sha256(ogg.read_bytes()).hexdigest())
    print(json.dumps(info),flush=True)
    assert -21 < lufs < -15 and peak < -1 and jump < .025 and err < .012
    (folder/'score.json').write_text(json.dumps(info,indent=2)+'\n',encoding='utf-8')
    for name, a, b in [('entrance',0,26.88),('climax',62.88,90.72),('jinwu',26.4,49.92)]:
        clip = x[round(a*RATE):round(b*RATE)].copy()
        if a:
            clip[:4800] *= np.linspace(0,1,4800)[:,None]
        clip[-12000:] *= np.linspace(1,0,12000)[:,None]
        sf.write(folder/(name+'.wav'),clip,RATE,subtype='PCM_16')


if __name__ == '__main__':
    main()
