"""Compose and render Tanggu's one-time entrance and repeating battle score."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np
import soundfile as sf


from tanggu_mix import KIT, RATE, Sampler, render

PPQ = 480
EIGHTH = .24
FRAMES = round(EIGHTH * RATE)

# The bass and two upper string voices are written together. The voices stay
# within narrow ranges so changes are heard as motion, not fresh block chords.
VOICINGS = {
    'Dm': (38, 57, 65), 'Dm/C': (36, 57, 62), 'Dm/F': (41, 57, 62),
    'Bb': (34, 58, 65), 'Gm': (43, 58, 62), 'Gm/Bb': (34, 55, 62),
    'F': (41, 57, 65), 'F/A': (45, 57, 60), 'C/E': (40, 55, 60),
    'C7': (36, 58, 64), 'A7': (33, 55, 61), 'A7/E': (40, 55, 61),
    'A5': (33, 57, 64),
    # At cadences the soloist supplies C#5. G3 falls to F3, E4 to D4;
    # the open fifth is omitted from the tonic until the melody reaches A.
    'V7': (33, 55, 64), 'i': (38, 53, 62),
}

# Three 7/8 bars (3+2+2), then a breath at the end of each phrase (9/8).
METERS = (7, 7, 7, 9) * 2

# Each tune entry specifies its harmony and its own melodic accents, in eighths.
# The D-F-G-A cell recurs in A and D. Its G is a passing note into A.
THEME = (
    ('i', ((0, 74), (2, 77), (3.5, 79), (4, 81))),
    ('Dm/C', ((1, 81), (3, 77), (5.5, 74))),
    ('Bb', ((.5, 77), (2, 74), (3.5, 77))),
    ('A5', ((.5, 76), (3, 81))),
    ('Dm', ((.5, 74), (2, 77), (3.5, 79), (4, 81))),
    ('Gm/Bb', ((1, 82), (3.5, 79), (5.5, 74))),
    ('V7', ((.5, 76), (2.5, 79), (4, 76), (5, 73))),
    ('i', ((0, 74), (4, 69), (5.5, 74))),
)
PURSUIT = (
    ('Dm', ((.5, 74), (1.5, 77), (2.5, 79), (3, 81), (5, 77), (6, 74))),
    ('Bb', ((0, 77), (2, 74), (4.5, 70))),
    ('Gm', ((.75, 74), (2.5, 79), (4.5, 82))),
    ('A7', ((0, 81), (3, 79), (5.5, 76))),
    ('Dm/F', ((.5, 77), (2, 81), (3.5, 84), (4, 86))),
    ('Gm', ((0, 86), (2.5, 82), (4.5, 79))),
    ('Gm', ((.5, 79), (2, 82), (4, 79))),
    ('C7', ((1, 79), (3, 84), (5, 79), (6, 76))),
)
BRIDGE = (
    ('F', ((0, 77), (3, 81), (6, 82))),
    ('C/E', ((0, 84), (4, 79))),
    ('Dm', ((0, 74), (2.5, 77), (5, 79))),
    ('F/A', ((0, 81), (5, 77))),
    ('Bb', ((.5, 77), (3.5, 82))),
    ('Gm', ((0, 79), (3.5, 82))),
    ('A7/E', ((.5, 81), (4.5, 79))),
    ('V7', ((.5, 76), (4, 79), (5, 76), (7, 73))),
)
CLIMAX = (
    ('i', ((0, 74), (2, 77), (3.5, 79), (4, 81))),
    ('Dm/C', ((.5, 81), (3, 77), (5, 74))),
    ('Bb', ((0, 77), (3, 74), (4.5, 77))),
    ('V7', ((.5, 76), (3, 81), (5, 76), (7.5, 73))),
    ('i', ((0, 74), (2, 77), (3.5, 79), (4, 81))),
    ('Gm/Bb', ((.5, 82), (3, 79), (5, 74))),
    ('V7', ((.5, 76), (2.5, 79), (4, 76), (5, 73))),
    ('i', ((0, 74), (6, 77))),
)
# Each pair of bars is a complete phrase. A dash leaves the soloist out,
# not the bass, inner voices or rhythm section. Lower strings answer the flute.
# A/B/C/D/E = theme, pursuit, bridge, crest and abbreviated return.
ARRANGEMENTS = {
    'battle': ('vvvv', '-v-v', 'f--f', 'v-vv', '--ff'),
    'wind':   ('ff-v', 'v--v', '-ff-', 'vv-v', 'f--f'),
    'ember':  ('ll-f', 'v-v-', 'f--f', '-vvv', 'l--l'),
}

# End the reprise with the answer, without replaying the entire eight-bar call.
ANSWER = (
    ('Dm', ((0, 81), (3, 77), (5, 74))),
    ('Dm/C', ((0, 72), (3, 69))),
    ('Bb', ((0, 70), (4, 74))),
    ('A5', ((0, 76), (4, 69))),
    ('Dm', ((0, 69), (3, 74), (5, 77))),
    ('Gm/Bb', ((0, 79), (3, 74))),
    ('V7', ((.5, 76), (3, 79), (5, 73))),
    ('i', ((0, 74), (4, 69), (6, 74))),
)


def vlq(value):
    data = [value & 127]
    while value > 127:
        value >>= 7
        data.insert(0, (value & 127) | 128)
    return bytes(data)


class Score:
    def __init__(self, arrangement):
        self.arrangement = arrangement
        self.events = []
        self.notes = []
        self.markers = {}
        self.tick = 0
        self.event(0, 0, b'\xff\x51\x03' + round(2 * EIGHTH * 1e6).to_bytes(3, 'big'))
        # Export a MIDI sketch alongside the sampled audio, including the bowed lead.
        for ch, patch, vol, pan in ((0, 107, 106, 52), (1, 73, 75, 73), (2, 43, 80, 62),
                                    (3, 48, 79, 54), (4, 45, 82, 57), (5, 48, 85, 59), (6, 41, 72, 79),
                                    (9, 0, 70, 71)):
            self.event(0, 0, bytes((0xc0 | ch, patch)))
            for ctrl, value in ((7, vol), (10, pan), (91, 0), (93, 0)):
                self.event(0, 0, bytes((0xb0 | ch, ctrl, value)))

    def event(self, tick, priority, data):
        self.events.append((tick, priority, data))

    def mark(self, label):
        assert label not in self.markers
        self.markers[label] = round(self.tick * (FRAMES / (PPQ / 2)))
        text = label.encode('ascii')
        self.event(self.tick, 0, b'\xff\x06' + vlq(len(text)) + text)

    def note(self, ch, pitch, at, duration, velocity):
        start = self.tick + round(at * PPQ / 2)
        stop = self.tick + round((at + duration) * PPQ / 2)
        unit = 2 * FRAMES / PPQ
        self.notes.append((ch, pitch, round(start*unit), round(stop*unit), velocity))
        if ch in KIT:
            ch = 9
        self.event(start, 2, bytes((0x90 | ch, pitch, velocity)))
        self.event(stop, 1, bytes((0x80 | ch, pitch, 0)))

    def bar(self, size):
        self.event(self.tick, 0, bytes((255, 88, 4, size, 3, 24, 8)))
        self.tick += size * PPQ // 2

    def write(self, path):
        track, prev = bytearray(), 0
        for tick, _, data in sorted(self.events):
            track.extend(vlq(tick - prev) + data)
            prev = tick
        track.extend(vlq(max(0, self.tick - prev)) + b'\xff\x2f\x00')
        path.write_bytes(b'MThd\x00\x00\x00\x06\x00\x00\x00\x01' + PPQ.to_bytes(2, 'big')
                         + b'MTrk' + len(track).to_bytes(4, 'big') + track)


def harmony(s, chord, size, velocity, *, full=False):
    bass, lower, upper = VOICINGS[chord]
    s.note(2, bass, 0, size-.18, velocity)
    s.note(6, lower, .15, size-.43, velocity-9)
    s.note(3, upper, .25, size-.46, velocity-(5 if full else 12))


def sing(s, ch, bars, dynamics, breath=.9):
    """Write one breath or bow, tying pitches across bars and shaping the arch."""
    points = []
    cursor = 0
    for (size, notes), power in zip(bars, dynamics, strict=True):
        for at, pitch in notes:
            if not points or points[-1][1] != pitch:
                points.append((cursor+at, pitch, power))
        cursor += size
    # Let the line lean into the crest, then linger on the last change.
    # Keep phrase edges locked to the meter. Every adjacent pair shares one
    # boundary so the rubato never opens a hole between sustained notes.
    end = cursor - breath
    phrased = []
    for j, (at, pitch, level) in enumerate(points):
        phase = at/cursor
        offset = 0 if j == 0 else -.070*np.sin(np.pi*phase) + .095*phase**3
        phrased.append((at+offset, pitch, level))
    for j, (at, pitch, level) in enumerate(phrased):
        until = phrased[j+1][0] if j+1 < len(phrased) else end
        assert until > at, (phrased, end)
        arch = np.sin(np.pi*at/cursor)
        velocity = int(level + 6*arch - (3 if j == len(points)-1 else 0))
        s.note(ch, pitch, at, until-at, velocity)


KICK, RIM, SNARE, FLOOR, HAT, OPEN, TOM, CRASH = 36, 37, 38, 41, 42, 46, 48, 49


def hits(s, drum, pattern):
    # Times are eighths. Open hats always close before the next stick stroke.
    lengths = {KICK: .69, RIM: .42, SNARE: .81, FLOOR: 1.24, HAT: .34,
               OPEN: .84, TOM: .96, CRASH: 6.2}
    for at, velocity in pattern:
        s.note(drum, drum, at, lengths[drum], velocity)


def kit(s, section, bar, size):
    # A familiar backbeat displaced by the short and long bars. The bridge
    # keeps time on the rim, leaving the flute a less crowded register.
    kicks = ((0, 2.5, 5), (0, 1.5, 4.5), (0, 4, 5.5), (0, 2.5, 5, 6.5),
             (0, 1.5, 5), (.5, 2, 4.5), (0, 2.5, 5.5), (0, 4.5, 6))[bar]
    level = (74, 81, 65, 86, 73)[section]
    if s.arrangement == 'wind':
        level -= 4
        if section != 3:
            kicks = (0, 4.5) if bar%2 == 0 else (1.5, 5)
    elif s.arrangement == 'ember' and section in (0, 1, 3):
        kicks = ((0, 2, 5.5), (0, 3.5), (.5, 2.5, 5), (0, 1.5, 5, 7.5))[bar%4]
    if section == 2 or (section == 4 and bar > 3):
        kicks = (0, 4.5) if bar%2 == 0 else (0,)
    hits(s, KICK, [(at, level + (2, -9, -4, -12)[j]) for j, at in enumerate(kicks)])
    fill = bar == 7 and section in (0, 2, 3)
    crash = (section, bar) in ((0, 0), (1, 0), (3, 0), (3, 4))
    if crash:
        hits(s, CRASH, [(0, 71 if section == 3 else 61)])
    if section == 2 or (s.arrangement == 'wind' and section in (0, 4)):
        hits(s, RIM, [(3.03, 66)])
    else:
        hits(s, SNARE, [(3.024, level-1)])
        if size == 9 and not fill:
            hits(s, SNARE, [(7.025, level-7)])
        if section in (1, 3) and bar%2 == 1 and not fill:
            hits(s, SNARE, [(2.48, 40), (5.52, 43)])
    for pos in range(5 if fill else size):
        if s.arrangement == 'wind' and section != 3 and pos in (1, 4, 6):
            continue
        if (not pos and crash) or (section == 2 and pos not in (0, 2, 5, 7)):
            continue
        if pos == size-1 and section in (1, 3) and bar in (1, 3, 5):
            hits(s, OPEN, [(pos, 60)])
        else:
            power = (62, 43, 52, 56, 44, 60, 45, 53, 42)[pos]
            hits(s, HAT, [(pos + (.018 if pos%2 else 0), power+(level-74)//2)])
    if fill:
        hits(s, SNARE, [(5, 65), (5.5, 51)])
        hits(s, TOM, [(6, 73), (6.5, 61)])
        hits(s, FLOOR, [(7.5, 79), (8.5, 64)])


def landing(s):
    # Leave the cadence to the rhythm section. The solo enters on the next downbeat.
    harmony(s, 'Gm/Bb', 7, 53)
    pulse(s, 'Gm/Bb', 7, 2, 58)
    hits(s, KICK, [(0, 70), (4.5, 62)])
    hits(s, RIM, [(3, 64)])
    hits(s, HAT, [(0, 57), (2, 45), (4, 51), (6, 44)])
    s.bar(7)
    harmony(s, 'V7', 9, 54)
    hits(s, KICK, [(0, 73), (5, 68)])
    hits(s, HAT, [(0, 54), (1, 43), (2, 47)])
    hits(s, SNARE, [(3.02, 76), (4.5, 47)])
    hits(s, TOM, [(5, 66), (5.5, 59), (6, 72)])
    hits(s, FLOOR, [(7, 76), (8, 82)])
    s.bar(9)


def pulse(s, chord, size, bar, power):
    # Low strings carry the metre between the melody's attacks. Strong notes
    # alternate with lighter re-bows, and every answer has its own pickup.
    bass, lower, _ = VOICINGS[chord]
    notes = ((0, 1.5, 3, 5, 6.5), (.5, 2, 3.5, 5), (0, 2.5, 3, 4.5, 5.5),
             (0, 1.5, 3, 4, 5.5, 7, 8.5))[bar%4]
    for j, at in enumerate(notes):
        if at >= size-.2:
            continue
        accent = j in (0, 2, 4)
        pitch = bass+12 if accent else lower
        # Short strokes answer the steady drums, with a lighter trailing bow.
        push = (0, .04, -.025, .055, -.04, .025, -.03)[j]
        weight = (4, -10, 1, -13, 2, -9, -5)[j]
        s.note(4, pitch, at + push, .64 if accent else .42, power+weight)


def opening(s, *, returning=False):
    # Only the coda recalls the theme over the opening rhythm. Keep the last
    # four bars common so all solo and reverb tails clear before the wrap.
    if returning:
        sing(s, 1, [(7, [(.25, 74), (2, 77), (3.5, 79), (4, 81)]),
                    (9, [(0, 81), (2, 77), (4, 74)])], [61, 64], breath=1.4)
    for i, (size, chord) in enumerate(((7, 'Dm'), (9, 'Dm/C'), (7, 'Bb'), (9, 'A5'))):
        harmony(s, chord, size, 48+i*2)
        if s.arrangement == 'wind':
            if i >= 2:
                pulse(s, chord, size, i, 53+i*2)
            hits(s, KICK, [(0, 64+i)])
            hits(s, RIM, [(3.03, 57+i)])
            hits(s, HAT, [(2, 48), (5, 44)])
        elif s.arrangement == 'ember':
            pulse(s, chord, size, i, 57+i*2)
            hits(s, KICK, [(0, 66+i), (3.5, 59+i)])
            hits(s, FLOOR, [(2, 55), (5, 60)])
            hits(s, TOM, [(4.5, 52+i)])
        else:
            pulse(s, chord, size, i, 56+i*2)
            hits(s, KICK, [(0, 67+i), (4.5 if i%2 else 5, 58+i)])
            hits(s, RIM, [(3.03, 60+i)])
            hits(s, HAT, [(at, 48+(6 if at == 0 else 0)) for at in (0, 2, 5)])
        if returning and i in (0, 1):
            hits(s, FLOOR, [(size-1.5, 59)])
        if returning and i == 1:
            s.note(0, 69, 7.6, 1.1, 54)
        s.bar(size)
    landing(s)


def battle(s, cycle):
    sections = (
        ('A_Theme', THEME, 70, 58),
        ('B_Pursuit', PURSUIT, 74, 66),
        ('C_Bridge', BRIDGE, 65, 56),
        ('D_Climax', CLIMAX, 80, 70),
        ('E_Answer', ANSWER, 65, 58),
    )
    for section, (name, phrase, lead_gain, string_gain) in enumerate(sections):
        s.mark(f'{name}_{cycle}')
        for i, (size, (chord, notes)) in enumerate(zip(METERS, phrase, strict=True)):
            shape = (0, -3, 2, -2, 0, 2, 4, -3)[i]
            if section == 2:
                shape = (0, 1, 2, 2, 1, 0, -1, -2)[i]
            if section == 4:
                shape = (8, 6, 5, 4, 4, 2, 0, -2)[i]
            harmony(s, chord, size, string_gain+shape, full=section == 3)
            role = ARRANGEMENTS[s.arrangement][section][i//2]
            if i%2 == 0 and role != '-':
                channel = 1 if role == 'f' else 5
                shift = -12 if role == 'l' else 0
                bars = [(METERS[k], [(t, pitch+shift) for t, pitch in phrase[k][1]])
                        for k in (i, i+1)]
                # Leave room for breaths only at cadences. Carry the last E of
                # pursuit into the F-major bridge and the C# into the climax.
                pause = (.48, 1.12, .65, 1.0)[i//2]
                if section in (1, 2) and i == 6:
                    pause = 0
                power = lead_gain+shape-(5 if role == 'f' else 0)
                sing(s, channel, bars, [power, power-1], pause)
            if i in (3, 7) and section in (0, 3, 4):
                s.note(0, 69 if i == 3 else 74, size-.85, 1.15, 55)
            if not (s.arrangement == 'wind' and section == 2 and i in (1, 3, 5)):
                pulse(s, chord, size, i, (65, 74, 59, 80, 64)[section]+shape)
            kit(s, section, i, size)
            s.bar(size)
    s.mark(f'F_Turnaround_{cycle}')
    # Two bars of descending answer, then reprise the opening over toms.
    # The final four bars are identical to the first lead-in, including effects tails.
    sing(s, 5, [(6, [(0, 74), (2, 72), (4, 69)]),
                (6, [(0, 67), (2.5, 69), (4, 73)])], [66, 63], breath=.42)
    harmony(s, 'Dm/C', 6, 60)
    hits(s, KICK, [(0, 73), (3.5, 64)])
    hits(s, SNARE, [(3, 69)])
    hits(s, TOM, [(1.5, 60), (4, 66)])
    hits(s, FLOOR, [(5, 74)])
    s.bar(6)
    harmony(s, 'A7', 6, 57)
    hits(s, KICK, [(0, 72)])
    hits(s, TOM, [(0, 71), (1.5, 60)])
    hits(s, FLOOR, [(3, 76), (4, 61)])
    s.bar(6)
    s.mark(f'G_OpeningEcho_{cycle}')
    opening(s, returning=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('samples', 'ffmpeg', 'work-dir'):
        parser.add_argument(f'--{name}', type=Path, required=True)
    parser.add_argument('--arrangement', choices=ARRANGEMENTS, default='wind')
    parser.add_argument('--stems', action='store_true')
    args = parser.parse_args()
    folder = args.work_dir.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    s = Score(args.arrangement)
    s.mark('Intro')
    opening(s)
    battle(s, 1)
    battle(s, 2)
    s.mark('End')
    s.write(folder / 'tanggu_score.mid')
    start, end = (s.markers[f'A_Theme_{i}'] for i in (1, 2))
    # Both the written notes and rendered stems must leave the intro lead-free.
    assert min(n[2] for n in s.notes if n[0] in (0, 1, 5)) == start
    sampler = Sampler(args.samples.resolve(), bamboo=args.arrangement == 'wind')
    drums_until = 10*RATE if args.arrangement == 'wind' else 0
    dry, echoes, room = render(s.notes, s.markers['End'], (start, end-start), EIGHTH,
                                sampler, folder if args.stems else None, drums_until=drums_until)
    audio = dry + echoes + room
    def rms(x):
        return float(np.sqrt(np.mean(x**2)))
    fx_levels = {name: round(float(20*np.log10(rms(bus[:end])/rms(dry[:end]))), 2)
                 for name, bus in [('delay', echoes), ('hall', room)]}
    print('Wet returns relative to direct mix', fx_levels, flush=True)
    # Match playback loudness for a short A/B of the same phrase.
    segment = 16*RATE
    clips = {'dry': dry[:segment].copy(), 'wet': audio[:segment].copy()}
    target = min(.105, *(rms(x)*.86/np.max(abs(x)) for x in clips.values()))
    for name, clip in clips.items():
        clip *= target/rms(clip)
        clip[-4800:] *= np.linspace(1, 0, 4800)[:, None]
        sf.write(folder / f'{name}.wav', clip, RATE, subtype='PCM_16')
    del dry, echoes, room
    audio = .88*np.tanh(audio*(.127/rms(audio[start:end]))/.88)
    assert rms(audio[:start]) < rms(audio[start:end])
    # Cut just before the beat, on a low slope of the continuous performance.
    # Shift the entire take equally so the in-game loop offset stays sample exact.
    radius = round(.009*RATE)
    local = audio[start-radius-1:start+1]
    cost = np.max(abs(local[1:]), axis=1) + 5*np.max(abs(np.diff(local, axis=0)), axis=1)
    preroll = radius - int(np.argmin(cost))
    if preroll:
        audio = np.pad(audio, ((preroll, 0), (0, 0)))
    master, ogg = folder / 'tanggu_battle.flac', folder / 'tanggu_battle.ogg'
    sf.write(master, audio[:end], RATE, subtype='PCM_24')
    subprocess.run([str(args.ffmpeg.resolve()), '-y', '-loglevel', 'error', '-i', str(master),
                    '-c:a', 'libvorbis', '-q:a', '7', '-metadata', 'title=Tanggu - Duel at Fusang',
                    '-metadata', f'LOOPSTART={start}', '-metadata', f'LOOPEND={end}', str(ogg)], check=True)
    decoded, sr = sf.read(ogg, dtype='float32', always_2d=True)
    assert sr == RATE and len(decoded) == end and np.max(abs(decoded)) < .99
    # Compare the actual wrap against the uninterrupted second take of the same phrase.
    width = RATE // 10
    reference = audio[end:end+width]
    error = float(np.sqrt(np.mean((decoded[start:start+width]-reference)**2)))
    boundary = float(np.max(abs(decoded[-1]-decoded[start])))
    assert error < .012 and boundary < .02, (error, boundary)
    stages = {k: v for k, v in s.markers.items() if k.endswith('_1') or k == 'Intro'}
    limits = [*stages.values(), end]
    levels = {name: round(float(10*np.log10(np.mean(decoded[a:b]**2))), 2)
              for name, (a, b) in zip(stages, zip(limits, limits[1:]), strict=True)}
    print('Section RMS (dBFS):', levels)

    # Compare the repeated lead-in in the uncompressed performance as well as the encoded wrap.
    overlap = RATE if drums_until else 4*RATE
    assert np.allclose(audio[start-overlap:start], audio[end-overlap:end], atol=1e-5)
    preview_end = start + 8 * RATE
    if args.arrangement == 'wind':
        preview = decoded[start-2*RATE:start+10*RATE].copy()
        preview[:RATE//8] *= np.linspace(0, 1, RATE//8)[:, None]
        preview[-RATE//3:] *= np.linspace(1, 0, RATE//3)[:, None]
        sf.write(folder/'dizi_preview.wav', preview, RATE, subtype='PCM_16')
    entrance = decoded[:start+10*RATE].copy()
    entrance[-RATE//4:] *= np.linspace(1, 0, RATE//4)[:, None]
    sf.write(folder / 'intro_to_theme.wav', entrance, RATE, subtype='PCM_16')
    wrap = np.concatenate((decoded[end-16*RATE:], decoded[start:start+12*RATE]))
    sf.write(folder / 'drumkit_wrap.wav', wrap, RATE, subtype='PCM_16')
    bridge = decoded[32*RATE:50*RATE].copy()
    fade = np.linspace(0, 1, RATE//5)[:, None]
    bridge[:len(fade)] *= fade
    bridge[-len(fade):] *= fade[::-1]
    sf.write(folder / 'bridge.wav', bridge, RATE, subtype='PCM_16')
    sf.write(folder / 'tanggu_sequence_preview.wav', np.concatenate((decoded, decoded[start:preview_end])),
             RATE, subtype='PCM_16')
    report = dict(arrangement=args.arrangement, drums_only_seconds=drums_until/RATE, loop_start_sample=start, loop_end_sample=end, sample_rate=RATE,
                  marker_seconds={k: v/RATE for k, v in stages.items()}, section_rms_dbfs=levels,
                  boundary_jump=boundary, reference_rms_error=error,
                  runtime_music_sha256=hashlib.sha256(ogg.read_bytes()).hexdigest(),
                  wet_relative_db=fx_levels, sample_count=len(sampler.used), preroll_samples=preroll)
    (folder / 'samples.json').write_text(json.dumps(sampler.fingerprint(), indent=2), encoding='utf-8')
    (folder / 'score.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print('TANGGU_SCORE_PASS', json.dumps(report), flush=True)


if __name__ == '__main__':
    main()
