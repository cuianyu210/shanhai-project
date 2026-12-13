"""Offline sampled instruments and stereo mix for the Tanggu score."""

from dataclasses import dataclass
from fractions import Fraction
from functools import lru_cache
import hashlib
from math import cos, pi, sin
import re

import numpy as np
from scipy import signal
import soundfile as sf

RATE = 48000
PITCHES = dict(C=0, D=2, E=4, F=5, G=7, A=9, B=11)


@dataclass(frozen=True)
class Voice:
    name: str
    attack: float
    decay: float
    sustain: float
    release: float
    cut_low: int
    eq_frequency: int
    eq_db: float
    cut_high: int
    pan: float
    gain: float
    delay: float
    hall: float


VOICES = {
    0: Voice('zither', .016, .49, .58, .32, 175, 2600, -3.5, 6600, -.25, .54, .13, .23),
    1: Voice('flute', .037, .24, .85, .15, 195, 3400, -2.5, 10700, .18, .365, .24, .24),
    2: Voice('bass', .078, .31, .78, .10, 36, 280, -3.0, 2400, 0, .53, 0, .09),
    3: Voice('upper_strings', .12, .34, .80, .21, 190, 490, -2.2, 4400, .37, .34, 0, .29),
    4: Voice('short_bow', .010, .095, .51, .074, 58, 380, -2.7, 5400, -.13, 1.03, 0, .14),
    5: Voice('bowed_lead', .065, .45, .91, .20, 190, 3100, -2.2, 8300, -.09, .65, .13, .25),
    6: Voice('low_strings', .096, .28, .78, .18, 125, 370, -2.6, 4100, -.38, .40, 0, .27),
    13: Voice('horn', .134, .55, .92, .27, 112, 450, -1.8, 3300, .40, .255, 0, .45),
    # Internal buses use GM percussion note numbers. All are played on MIDI channel 10.
    36: Voice('kick', .001, .19, .12, .09, 33, 250, -4, 6000, 0, .78, 0, .055),
    38: Voice('snare', .002, .20, .45, .13, 105, 710, -2, 12000, -.05, .91, 0, .17),
    37: Voice('rim', .002, .12, .35, .09, 160, 2400, -2, 8700, -.10, .82, 0, .13),
    42: Voice('closed_hat', .001, .09, .32, .04, 1050, 5700, -3, 13000, -.24, .64, 0, .09),
    46: Voice('open_hat', .002, .21, .45, .035, 1050, 4700, -3, 12500, -.24, .43, 0, .12),
    48: Voice('rack_tom', .002, .29, .34, .14, 62, 350, -3, 9600, -.25, .94, 0, .16),
    41: Voice('floor_tom', .002, .32, .34, .16, 45, 250, -3, 8500, .33, .94, 0, .16),
    49: Voice('crash', .002, .67, .44, .37, 490, 4800, -2, 13200, .27, .66, 0, .19),
}

COLLECTIONS = {
    'zither': ('*_*_1.wav', r'([A-G]#?\d)_(mf|f)_1', {'mf': 1, 'f': 2}),
    'flute': ('LDFlute_*.wav', r'LDFlute_susNV_([A-G]#?\d)_v([123])_1', None),
    'cello': ('susvib_*.wav', r'susvib_([A-G]#?\d)_v([13])_1', None),
    'violin': ('VlnEns_*.wav', r'VlnEns_susVib_([A-G]#?\d)_v([12])', None),
    'short_bow': ('spic_*.wav', r'spic_([A-G]#?\d)_v([12])_RR[12]', None),
    'kick': ('BDrumNew*', r'BDrumNew_hit_v([357])_rr[12]_Sum', None),
    'snare': ('Snare3M*', r'Snare3M_HitSN_v([2345])_rr[12]_Mid', None),
    'rim': ('Snare3M*', r'Snare3M_Xstick_v(2)_rr[12]_Mid', None),
    'closed_hat': ('HiHat*', r'HiHat_HitC_v([1234])_rr[12]_Mid', None),
    'open_hat': ('HiHat*', r'HiHat_Hit(O)_rr[12]_Mid', {'O': 1}),
    'rack_tom': ('TomH*', r'TomH_HitS_v([234])_rr[12]_Mid', None),
    'floor_tom': ('TomL*', r'TomL_HitS_v([234])_rr[12]_Mid', None),
    'crash': ('susCymb1*', r'susCymb1_hit_stick_(mp|f)1', {'mp': 1, 'f': 2}),
}
KIT = {key: config.name for key, config in VOICES.items() if key >= 36}
LIBRARY_BY_CHANNEL = {0: 'zither', 1: 'flute', 2: 'cello', 3: 'violin', 4: 'short_bow',
                      5: 'violin', 6: 'cello', 13: 'horn', **KIT}


def pitch_number(name):
    # Both sample sets use C3 for middle C.
    return 12*(int(name[-1])+2) + PITCHES[name[0]] + int('#' in name)


def fine_tune(audio, anchor):
    # Fit harmonics of the expected fundamental; the loudest FFT peak is often an overtone.
    span = min(len(audio), RATE//2)
    x = audio[:span].mean(axis=1)
    fft = abs(np.fft.rfft(x*np.hanning(span), n=RATE*2))
    offsets = np.linspace(-.50, .50, 121)
    hz = 440*2**((anchor + offsets - 69)/12)
    grid = np.arange(len(fft)) / 2
    score = sum(np.interp(hz*h, grid, fft) / h**.70 for h in range(1, 7))
    return float(anchor + offsets[np.argmax(score)])


DIZI = 'DiZi_Chinese_Flute_Sample.ogg'
# Separate takes from the CC0 performance. Avoid finger changes inside each cut.
# (start, end, measured Hz, relative level of upper register)
DIZI_TAKES = {
    'bright': (5.196, 5.721, 895, .47),
    'held': (6.040, 6.833, 1004, .80),
    'soft': (12.387, 12.805, 884, .41),
}


@lru_cache(maxsize=8)
def bamboo_take(path, take):
    """Retain the actual waveform, including the player's air and membrane noise."""
    a, b, hz, colour = DIZI_TAKES[take]
    sr = sf.info(path).samplerate
    x, _ = sf.read(path, start=round(a*sr), stop=round(b*sr), always_2d=True)
    # Track just the fundamental to locate period boundaries in the original.
    # Read samples on that clock; no oscillator bank or synthetic noise layer.
    t = np.arange(len(x))/sr
    base = x.mean(axis=1)*np.exp(-2j*pi*hz*t)
    slow = signal.sosfiltfilt(signal.butter(3, 33, fs=sr, output='sos'), base, padtype='even', padlen=1600)
    cycles = hz*t + np.unwrap(np.angle(slow))/(2*pi)
    assert np.all(np.abs(np.diff(cycles)*sr/hz-1) < .065), 'Unstable pitch inside dizi take'
    # Reduce the recorder's harsh upper peak without flattening quiet details.
    body = signal.sosfiltfilt(signal.butter(2, 1.47*hz, fs=sr, output='sos'), x, axis=0)
    x = body + colour*(x-body)
    power = signal.sosfiltfilt(signal.butter(2, 12, fs=sr, output='sos'), x*x, axis=0)
    x /= np.sqrt(np.maximum(power.mean(axis=1), .12*np.mean(x*x)))[:,None]**.76
    x *= .234/np.std(x)
    return cycles, x


def bamboo_note(path, pitch, velocity, t, duration, salt, joined, connected):
    rng = np.random.default_rng(salt)
    hz = 440*2**((pitch-69)/12)
    # Lean into a new fingering; never retrigger the tongue within a phrase.
    cents = -rng.uniform(2, 5) if joined else 0.
    bend = cents*np.exp(-t/(.021 if joined else .048))
    progress = np.minimum(t/duration, 1.)
    swell = np.sin(pi*progress**rng.uniform(.72,1.32))
    if joined:
        bend += rng.uniform(-2, 2)*swell
    if not connected:
        bend -= 16*np.clip((t-duration+.060)/.19, 0, 1)**2
    pos = np.cumsum(2**(bend.astype(float)/1200)*hz/RATE)
    # Count the cycles the note actually needs, including its legato overlap.
    # Never recycle a short take when a single continuous recording fits.
    take = 'held'
    if 74 < pitch <= 79 or (pitch >= 81 and velocity >= 73):
        take = 'soft' if velocity < 64 else 'bright'
    cycles, source = bamboo_take(path, take)
    if pos[-1] > cycles[-1]-cycles[0]-26:
        take = 'held'
        cycles, source = bamboo_take(path, take)
    first, last = int(np.ceil(cycles[0]))+12, int(cycles[-1])-12
    span = last-first
    out = np.empty((len(t),2))
    if pos[-1] <= span:
        # Stay in the stable part of the held take for exposed phrase entries.
        start = first + (span-pos[-1])*(.59 if not joined else rng.uniform(.24,.74))
        for ch in range(2):
            out[:,ch] = np.interp(start+pos, cycles, source[:,ch])
    else:
        # Only the longest sustains exceed the whole recording. Use the full
        # span before each return and a broad, phase-aligned handoff.
        assert pitch > 74, 'Low dizi line requires a continuous take'
        overlap = round(hz*.14)
        cursor = 0
        while True:
            sl = slice(np.searchsorted(pos,cursor), np.searchsorted(pos,cursor+span))
            offset = pos[sl]-cursor
            weight = .5-.5*np.cos(pi*np.minimum(offset/overlap,1))
            for ch in range(2):
                segment = np.interp(first+offset,cycles,source[:,ch])
                if cursor:
                    join = offset < overlap
                    segment[join] += (1-weight[join])*(out[sl,ch][join]-segment[join])
                out[sl,ch] = segment
            if cursor+span > pos[-1]:
                break
            cursor += span-overlap
    # A breath opens into a brighter tone, then relaxes. Higher notes have a
    # softer upper register; keep the lower notes' characteristic odd partials.
    top = np.interp(pitch,[69,74,77,81,82],[4300,4200,4060,3350,3250])
    # Match phase between the two colours through zero-phase filters.
    core = signal.sosfiltfilt(signal.butter(2, top, fs=RATE, output='sos'),out,axis=0)
    edge = signal.sosfiltfilt(signal.butter(2, 6000, fs=RATE, output='sos'),out,axis=0)
    opening = (.07+.30*swell)*np.clip((velocity-47)/26,.4,1)
    raw = out
    out = core + opening[:,None]*(edge-core)
    if take == 'held':
        # Carry air from the soft upper take around the high shelf. Remove the
        # pitched peaks from this parallel path so the edge stays breathy.
        air = bandpass(raw, 2500, 8500)
        for h in range(1, int(11000/hz)+1):
            air = signal.filtfilt(*signal.iirnotch(hz*h, 6*h, fs=RATE), air, axis=0)
        out += air*(.013*np.std(out)/max(np.std(air),1e-8))
    # The short recorded cuts contain beating. Stabilise body and membrane
    # independently before applying the single musical swell below. Share
    # gain between channels and keep the actual recorded air in both bands.
    body = signal.sosfiltfilt(signal.butter(5, 1.45*hz, fs=RATE, output='sos'), out, axis=0)
    def steady(band, depth):
        power = np.mean(band**2, axis=1)
        smooth = signal.sosfiltfilt(signal.butter(2, 63, fs=RATE, output='sos'),
                                    power, padtype='even', padlen=1200)
        ref = np.median(smooth)
        gain = np.clip(ref/np.maximum(smooth,.2*ref), .27, 3.5)**(.5*depth)
        return band*gain[:,None]
    # Suppress beating inside the first partial, leaving the air intact.
    clock = np.exp(2j*pi*pos)[:,None]
    guide = signal.sosfiltfilt(signal.butter(2, 9, fs=RATE, output='sos'),
                               body*clock.conj(), axis=0, padtype='even', padlen=3800)
    direct = 2*(guide*clock).real
    out = steady(.92*direct+.08*body, .92) + steady(out-body, .72)
    out *= .224/np.std(out)
    return (out*(.80+.26*swell)[:,None]).astype(np.float32)


class Sampler:
    def __init__(self, root, *, bamboo=False):
        self.bamboo = bamboo
        self.root = root
        self.collections = {}
        self.used = set()
        horns = [(path, pitch_number(path.stem.split('_')[2]), 2)
                 for path in sorted(root.glob('MOHorn_sus_*_v2_1.wav'))]
        if horns:
            self.collections['horn'] = horns
        for bank, (glob, pattern, layers) in COLLECTIONS.items():
            if bamboo and bank == 'flute':
                self.collections[bank] = [(root/DIZI, None, 1)]
                continue
            samples = []
            for path in sorted(root.glob(glob)):
                match = re.fullmatch(pattern, path.stem)
                if not match:
                    continue
                if bank in KIT.values():
                    pitch, velocity = None, layers[match[1]] if layers else int(match[1])
                else:
                    pitch = pitch_number(match[1])
                    velocity = layers[match[2]] if layers else int(match[2])
                samples.append((path, pitch, velocity))
            if not samples:
                raise FileNotFoundError(f'Missing {bank} in {root}')
            self.collections[bank] = samples

    @lru_cache(maxsize=None)
    def load(self, path, pitch):
        x, source_rate = sf.read(path, dtype='float32', always_2d=True)
        assert np.isfinite(x).all() and x.shape[1] in (1, 2), path
        # Keep a sliver of the natural attack, discarding the leading recording silence.
        level = np.max(abs(x), axis=1)
        onset = np.flatnonzero(level > .035*np.max(level))[0]
        x = x[max(0, onset-round(.010*source_rate)):][:round(4.5*source_rate)]
        x -= x.mean(axis=0)
        fraction = Fraction(RATE, source_rate)
        if fraction != 1:
            x = signal.resample_poly(x, fraction.numerator, fraction.denominator, axis=0)
        center = fine_tune(x, pitch) if pitch is not None else 0
        # A robust reference preserves transients, while matching sampled dynamics.
        x *= .68 / max(np.max(abs(x)), 1e-6)
        if x.shape[1] == 1:
            x = np.repeat(x, 2, axis=1)
        return x, center

    def voice(self, ch, pitch, velocity, gate, salt, join_in, join_out):
        bank = LIBRARY_BY_CHANNEL[ch]
        config = VOICES[ch]
        samples = self.collections[bank]
        distance = min(abs(midi-pitch) for _, midi, _ in samples) if samples[0][1] is not None else 0
        near = [s for s in samples if s[1] is None or abs(s[1]-pitch) == distance]
        levels = sorted({s[2] for s in near})
        target = levels[min(len(levels)-1, max(0, int((velocity-45)*len(levels)/49)))]
        selected = [s for s in near if s[2] == target]
        path, root, _ = selected[salt % len(selected)]
        self.used.add(path)
        release = join_out / RATE if join_out else config.release
        attack = join_in / RATE if join_in else config.attack
        count = gate+round(release*RATE)
        if path.name == DIZI:
            time = np.arange(count)/RATE
            x = bamboo_note(path, pitch, velocity, time, gate/RATE, salt, join_in, join_out)
        else:
            audio, center = self.load(path, root)
            ratio = 2**((pitch-center)/12) if root is not None else 1.
            if ch == 36:
                ratio = .74
            if join_in:
                audio = audio[round((.36 + (salt % 125)*.001)*RATE):]
            count = min(int((len(audio)-1)/ratio), count)
            time = np.arange(count,dtype=np.float32)/RATE
            at = np.arange(count)*ratio
            floor = at.astype(int)
            frac = (at-floor).astype(np.float32)[:,None]
            x = audio[floor]*(1-frac) + audio[floor+1]*frac
        progress = np.clip(time/attack, 0, 1)
        rise = np.sin(progress*pi/2) if join_in else progress**2 * (3-2*progress)
        decay = config.sustain + (1-config.sustain)*np.exp(-np.maximum(time-attack, 0)*3/config.decay)
        tail = np.cos(np.clip((time-gate/RATE)/release, 0, 1)*pi/2)
        if not join_out:
            tail *= tail
        if ch in (1, 5) and path.name != DIZI:
            # Preserve natural vibrato but smooth differences between sampled velocities.
            ref = audio[round(.15*RATE):round(.8*RATE)]
            target = .24 if ch == 1 else .13
            x *= np.clip(target / max(float(np.sqrt(np.mean(ref**2))), .01), .72, 1.8)
        if ch == 13:
            x *= .15 / max(np.std(audio[RATE//3:RATE]), .02)
        expression = 1 + (.045 if ch in (1, 2, 3, 5, 6) else .014)*np.sin(2*pi*.85*time)
        if path.name == DIZI:
            expression = 1.
        x *= (rise * decay * tail * expression * (velocity/90)**1.7 * config.gain)[:, None]
        # A short source can run out before note-off. Taper its last samples too.
        n = min(count, round(.014*RATE))
        x[-n:] *= np.linspace(1, 0, n)[:, None]
        x *= np.sqrt([1-config.pan, 1+config.pan])
        return x

    def fingerprint(self):
        return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(self.used)}


def filters(x, config):
    x = signal.sosfilt(signal.butter(2, config.cut_low, 'highpass', fs=RATE, output='sos'), x, axis=0)
    w = 2*pi*config.eq_frequency/RATE
    alpha, a = sin(w)/(2*.93), 10**(config.eq_db/40)
    x = signal.lfilter([1+alpha*a, -2*cos(w), 1-alpha*a],
                       [1+alpha/a, -2*cos(w), 1-alpha/a], x, axis=0)
    return signal.sosfilt(signal.butter(2, config.cut_high, 'lowpass', fs=RATE, output='sos'), x, axis=0)


def bandpass(x, low, high):
    sos = signal.butter(2, (low, high), 'bandpass', fs=RATE, output='sos')
    return signal.sosfilt(sos, x, axis=0).astype(np.float32)


def ping_pong(source, eighth):
    wet = np.zeros_like(source)
    echo = bandpass(source, 310, 3900)
    for repeat in range(1, 6):
        shift = round(1.5*eighth*RATE*repeat)
        wet[shift:] += (.66*.43**(repeat-1))*echo[:-shift, ::-1 if repeat%2 else 1]
    return wet


def hall(source):
    """A damped stereo impulse with early reflections, predelay and a diffuse tail."""
    wet = np.zeros_like(source)
    rng = np.random.default_rng(913)
    time = np.arange(round(RATE*2.15))/RATE
    tail = np.exp(-time*6.3) * (1-np.exp(-time*62))
    pre = round(.027*RATE)
    for channel in range(2):
        noise = rng.standard_normal((len(time), 2))
        response = bandpass(noise, 225, 4600)*tail[:, None]
        response /= np.linalg.norm(response)
        response *= np.array((.67, .36))[::1 if not channel else -1]
        for delay, gain in ((.006, .14), (.016, .095), (.032, .07), (.051, .049)):
            response[round(delay*RATE), channel] += gain
        for src in range(2):
            wet[pre:, channel] += signal.oaconvolve(source[:, src], response[:, src].astype(np.float32))[:len(source)-pre]
    return wet


def sampled_buses(notes, count, cycle, sampler):
    first_cycle = cycle[0]
    for ch, config in VOICES.items():
        events = sorted((n for n in notes if n[0] == ch), key=lambda n: n[2])
        if not events:
            continue
        bus = np.zeros((count, 2), dtype=np.float32)
        print('Rendering', config.name, len(events), 'events', flush=True)
        for i, (_, pitch, start, stop, velocity) in enumerate(events):
            repeatable_start = (start-first_cycle) % cycle[1]
            coin = repeatable_start * 1664525 + ch * 1013904223 + pitch*37
            if ch in (1, 5):
                # The two samples share a single equal-power transition centred
                # at the notated change. Short passing tones get shorter joins.
                def join(left, right):
                    if left[3] != right[2]:
                        return 0
                    return min(round((.039 if ch == 1 and sampler.bamboo else .083)*RATE), (left[3]-left[2])//2,
                               (right[3]-right[2])//2)
                incoming = join(events[i-1], events[i]) if i else 0
                outgoing = join(events[i], events[i+1]) if i+1 < len(events) else 0
                starts = start-incoming//2
                gate = stop-outgoing//2-starts
            else:
                incoming = outgoing = 0
                starts = max(0, start + (0 if ch in KIT or ch == 4 else (coin % 145)-72))
                gate = stop-start
            wave = sampler.voice(ch, pitch, velocity, gate, coin >> 12, incoming, outgoing)
            bus[starts:starts+len(wave)] += wave
        bus = filters(bus, config).astype(np.float32)
        if ch == 1 and sampler.root/DIZI in sampler.used:
            # Keep the membrane overtones while taming the narrow upper partials.
            bus = signal.sosfilt(signal.butter(2, 6700, 'lowpass', fs=RATE, output='sos'),
                                 bus, axis=0).astype(np.float32)
        yield ch, config, bus


def render(notes, frames, cycle, eighth, sampler, stem_dir=None, *, drums_until=0):
    count = frames + RATE
    dry = np.zeros((count, 2), np.float32)
    echo_source = np.zeros_like(dry)
    hall_source = np.zeros_like(dry)
    first_cycle = cycle[0]
    # Keep the opening edit out of the repeating coda. Fade the recorded strings
    # and their room return together, leaving the kit at its original level.
    if drums_until:
        fade_end = drums_until + round(2*eighth*RATE)
        assert fade_end < first_cycle
        fade = np.sin(np.linspace(0, pi/2, fade_end-drums_until))[:, None]**2
        kit_send = np.zeros((fade_end, 2), np.float32)
    for ch, config, bus in sampled_buses(notes, count, cycle, sampler):
        print(config.name, 'rms', round(float(np.sqrt(np.mean(bus**2))),5), flush=True)
        hall_source += config.hall*bus
        if drums_until:
            if ch in KIT:
                kit_send += config.hall*bus[:fade_end]
            else:
                bus[:drums_until] = 0
                bus[drums_until:fade_end] *= fade
        dry += bus
        if config.delay:
            echo_source += config.delay*bus
        if stem_dir:
            sf.write(stem_dir / f'{config.name}.wav', bus[:cycle[0]+cycle[1]], RATE, subtype='FLOAT')
    echoes = ping_pong(echo_source, eighth)
    del echo_source
    room = hall(hall_source + .16*echoes)
    if drums_until:
        drum_room = hall(kit_send)
        room[:drums_until] = drum_room[:drums_until]
        room[drums_until:fade_end] = drum_room[drums_until:]*(1-fade) + room[drums_until:fade_end]*fade
    if stem_dir:
        for name, bus in [('delay', echoes), ('hall', room)]:
            sf.write(stem_dir / f'{name}.wav', bus[:sum(cycle)], RATE, subtype='FLOAT')
    return dry, echoes, room
