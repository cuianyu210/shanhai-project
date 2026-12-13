'''Offline amplifier, field and mix buses for the mountain duel.'''
from collections import defaultdict
from math import pi
import numpy as np
import pyloudnorm as pyln
from scipy import signal
import soundfile as sf

from tanggu_mix import RATE, sampled_buses, bandpass, hall, ping_pong


def filt(x, hz, kind='lowpass', order=2):
    sos = signal.butter(order, hz, kind, fs=RATE, output='sos')
    return signal.sosfilt(sos, x, axis=0).astype(np.float32)


def curve(t, duration, attack, decay, sustain, release):
    rise = np.sin(np.minimum(t/attack, 1)*pi/2)**2
    hold = sustain + (1-sustain)*np.exp(-3*np.maximum(t-attack, 0)/decay)
    return rise * hold * np.cos(np.clip((t-duration)/release, 0, 1)*pi/2)**2


def amp(root, duration, strength, slide, seed):
    # Two separately excited takes. Each string has a pick transient, slight
    # stretch and a brighter bridge pickup. Distort the chord as a single signal.
    rng = np.random.default_rng(seed)
    mute = duration < .235
    release = .052 if mute else .165
    t = np.arange(round(RATE*(duration+release)))/RATE
    f = 440*2**((root-69)/12)
    bend = slide*np.maximum(1-t/.075, 0)**2 + .19*np.exp(-t/.027)
    bend += .026*np.sin(2*pi*4.8*t)*np.minimum(t*2, 1)
    base = np.cumsum(f*2**(bend/12))/RATE
    stereo = []
    for side in (-1,1):
        take = np.zeros_like(t)
        for string, (ratio, gain) in enumerate(((1,1), (1.5,.76), (2,.44))):
            pos = t - (.0031*string + rng.uniform(0, .0035))
            phase = 2*pi*base*ratio*(1 + .0018*side + rng.uniform(-.0009,.0009))
            phase += rng.uniform(0, 2*pi)
            voice = np.zeros_like(t)
            for h in range(1, 10):
                pickup = np.sin(h*.67)*np.sin(h*1.23)/h**1.17
                voice += pickup*np.sin(phase*h*(1+.000045*h*h))*np.exp(-t*h*(.56 if mute else .095))
            take += gain*voice*np.clip(pos/.002, 0, 1)
        pick = bandpass(rng.standard_normal(len(t)), 950, 5200)*np.exp(-t/.011)
        envelope = curve(t, duration, .0025, .105 if mute else .48, .22 if mute else .68, release)
        drive = filt((take+.21*pick)*envelope, 85, 'highpass')
        # Oversample the clipping stages to keep foldback out of the cabinet.
        up = signal.resample_poly(drive, 2, 1)
        pre = np.tanh(up*4.8 + .075) - np.tanh(.075)
        out = signal.resample_poly(np.tanh(pre*2.3), 1, 2)[:len(t)]
        # Cabinet roll-off, lower-mid notch and two close microphone reflections.
        cab = filt(filt(out, 103, 'highpass'), 4650+side*180, order=4)
        cab -= .41*bandpass(cab, 295, 620)
        cab += .32*bandpass(cab, 920, 2310)
        cab[39:] += .16*cab[:-39].copy()
        cab[71:] -= .10*cab[:-71].copy()
        cab *= curve(t,duration,.003,.14 if mute else .55,.50 if mute else .82,release)
        stereo.append(cab)
    pair = np.column_stack(stereo)
    return ((.83*pair+.17*pair[:,::-1]) * .138 * (strength/82)**1.9).astype(np.float32)


def bass(root, duration, strength):
    t = np.arange(round(RATE*(duration+.078)))/RATE
    # Fold higher bass notes down an octave, keeping upper partials for small speakers.
    midi = root-12 if root >= 40 else root
    phase = 2*pi*440*2**((midi-69)/12)*(t+.0007*(1-np.exp(-t*49)))
    body = np.sin(phase) + .25*np.sin(2*phase+.19) + .12*np.sin(3*phase)*np.exp(-t*2.6)
    return (.105*np.tanh(1.4*body)*curve(t,duration,.012,.3,.74,.078)*(strength/78)**1.6).astype(np.float32)


def mountain(n, start, end):
    # Generate the wind in an exactly repeating buffer with a separate attack
    # tail. The last 11.52 seconds also underlie the first approach.
    rng = np.random.default_rng(1803)
    t = np.arange(end-start)/RATE
    air = np.zeros((len(t),2), np.float32)
    for lo, hi, gain in ((83, 220, .011), (330, 710, .005), (1460, 3600, .0018)):
        noise = rng.standard_normal((len(t),2),dtype=np.float32)
        x = bandpass(np.vstack((noise[-RATE:],noise)),lo,hi)[RATE:]
        x *= gain/np.std(x)
        air += x
    curve_x = [0, 5, 14, 31, 38, 43, 51, 62, 77, 92, 96, 101, 106, 107.52]
    curve_y = [.35,.21,.09,.06,.42,.69,.23,.08,.15,.48,.91,.84,.55,.35]
    air *= np.interp(t, curve_x, curve_y)[:,None]
    for channel in range(2):
        air[:,channel] *= .85+.15*np.sin(2*pi*19*t/107.52+channel)
    wind = np.vstack((air[-start:], air, air[:n-end]))
    wind[:RATE//10] *= np.linspace(0,1,RATE//10)[:,None]
    return wind


def strike(channel, duration, power, sampler):
    if channel == 10:
        file = sampler.root/('gong_mf.wav' if power >= 70 else 'gong_2_mp.wav')
        sampler.used.add(file)
        x,_ = sampler.load(file,None)
        x = bandpass(x[:round((duration+.65)*RATE)], 105, 6800)
        t = np.arange(len(x))/RATE
        return x*curve(t,duration,.009,.6,.65,.65)[:,None]*(power/80)**2*.46
    t = np.arange(round((duration+.46)*RATE))/RATE
    pitch = 2*pi*(43*t+2.8*(1-np.exp(-t*27)))
    rumble = np.sin(pitch)*np.exp(-t*2.6)*.24
    noise = np.random.default_rng(78).standard_normal((len(t),2))
    splash = bandpass(noise, 68, 1450)*np.exp(-t[:,None]*3.3)*.33
    return (rumble[:,None]+splash)*curve(t,duration,.008,.55,.81,.46)[:,None]*(power/90)**2


def envelope(x, attack, release):
    # Five millisecond linked RMS windows; half-wave charge and a release pole.
    hop = RATE//200
    rms = np.sqrt((x[:len(x)//hop*hop]**2).reshape(-1,hop*2).mean(axis=1)+1e-12)
    a,r = np.exp(-.005/np.array([attack,release]))
    level = np.empty_like(rms)
    previous = 0.
    for i, value in enumerate(rms):
        c = a if value>previous else r
        previous = value + c*(previous-value)
        level[i] = previous
    return np.interp(np.arange(len(x)), np.arange(len(level))*hop+hop//2, level).astype(np.float32)


def compress(x, threshold, ratio, attack=.023, release=.14):
    over = np.maximum(20*np.log10(envelope(x, attack, release)+1e-8)-threshold,0)
    return x*10**((-over*(1-1/ratio)/20)[:,None])


def low_center(x):
    side = (x[:,0]-x[:,1])*.5
    low = filt(side, 123)
    x[:,0] -= low
    x[:,1] += low
    return x


PAD = 12


def warm_pad(pitch, duration, velocity, seed):
    """Sustained stereo oscillators. Slow colour drift, no clocked gates."""
    rng = np.random.default_rng(seed)
    release = .48
    t = np.arange(round((duration+release)*RATE))/RATE
    hz = 440 * 2**((pitch-69)/12)
    phi, drift = rng.uniform(0, 2*pi, 2)
    tone = .5 + .5*np.sin(2*pi*.113*t + drift)
    carrier = 2*pi*hz*t + phi
    center = .64*np.sin(carrier) + .16*np.sin(2*carrier+.4)
    sides = []
    for sign in (-1, 1):
        # Gentle beating in the upper partials; keep the fundamental stable.
        phase = carrier + sign*(.37*np.sin(2*pi*.19*t + drift) + .64)
        voice = center + .29*np.sin(phase) + (.11+.06*tone)*np.sin(3*phase)
        voice += .07*tone*np.sin(4*phase+.8) + .034*np.sin(5*phase)
        sides.append(voice)
    amp_env = curve(t, duration, .36, .92, .86, release)
    gain = .043*(velocity/64)**1.45
    return (np.column_stack(sides)*(amp_env*gain)[:,None]).astype(np.float32)


def mix(s, sampler, folder, *, repeat=True):
    start, end = s.markers['Standoff'], s.markers['Loop']
    period = end-start
    n = end+6*RATE
    notes = list(s.notes)
    # Include the following note of the held A: its outgoing legato changes
    # the breath duration and sample gain from the very start of the note.
    if repeat:
        notes.extend((ch,p,a+period,b+period,v) for ch,p,a,b,v in s.notes if start <= a < start+3*RATE)
    groups = defaultdict(lambda: np.zeros((n,2), np.float32))
    for ch, config, track in sampled_buses(notes, n, (start,period), sampler):
        name = {0:'Zither',1:'Dizi',5:'Bowed_lead',13:'Horn',
                36:'Kick',37:'Snare',38:'Snare',41:'Toms',48:'Toms',42:'Hats',46:'Hats',49:'Cymbal'}[ch]
        groups[name] += track
    del track
    assert not np.any(groups['Bowed_lead'][:10*RATE])
    assert not np.any(groups['Dizi'][:start])
    for ch,p,a,b,v in notes:
        if ch not in (7,8,10,11,PAD):
            continue
        dur = (b-a)/RATE
        if ch == PAD:
            name = 'Warm_pad'
            x = warm_pad(p, dur, v, ((a-start)%period)*128+p)
        elif ch == 7:
            name = 'Jinwu'
            x = amp(p,dur,v,s.bends.get(a if a<end else a-period,0), (a-start)%period)
        elif ch == 8:
            name = 'Synth_bass'
            x = bass(p,dur,v)[:,None]
        else:
            name = 'Gong' if ch == 10 else 'Impact'
            x = strike(ch,dur,v,sampler)
        groups[name][a:a+len(x)] += x[:n-a]
    groups['Warm_pad'] = bandpass(groups['Warm_pad'], 118, 1950)
    assert not np.any(groups['Warm_pad'][:10*RATE])
    # Plucks on the near left, softer horn calls behind the right shoulder.
    groups['Zither'] *= np.array([1.04,.66],np.float32)
    groups['Zither'] = compress(groups['Zither'], -26, 2.0, .008,.115)
    groups['Wind'] = mountain(n,start,end)
    # The two sidechains are driven from actual audio, never from gameplay events.
    duck = np.clip(envelope(groups['Kick'],.004,.085)/.115, 0, 1)
    solo = np.clip(envelope(groups['Dizi']+groups['Bowed_lead'],.025,.18)/.046, 0, 1)
    groups['Synth_bass'] *= (1-.34*duck[:,None])
    groups['Jinwu'] *= 1-.29*solo[:,None]
    call = np.clip(envelope(groups['Horn'],.08,.25)/.020,0,1)
    groups['Warm_pad'] *= (1-.19*solo-.32*call)[:,None]
    groups['Horn'] *= 1-.19*solo[:,None]
    groups['Jinwu'] = compress(groups['Jinwu'], -23, 1.8)
    groups['Snare'] = compress(groups['Snare'], -21, 1.7, .015)
    groups['Kick'] = compress(groups['Kick'], -20, 1.7, .019)
    groups['Dizi'] = compress(groups['Dizi'], -23, 1.6)
    groups['Bowed_lead'] = compress(groups['Bowed_lead'], -21, 1.6)
    room = np.zeros((n,2),np.float32)
    sends = {'Horn':.55,'Zither':.18,'Dizi':.24,'Bowed_lead':.24,'Jinwu':.095,'Warm_pad':.29,
             'Gong':.38,'Impact':.50,'Toms':.18,'Snare':.16,
             'Kick':.04,'Hats':.07,'Cymbal':.18}
    for name,gain in sends.items():
        room += groups[name]*gain
    # Send only the ends of breaths to the discrete delay. A 360 ms repeat
    # over the first held D sounded like a second tongue attack.
    tails = np.zeros(n, np.float32)
    onsets = {a for ch,_,a,_,_ in notes if ch == 1}
    for ch,_,a,b,_ in notes:
        if ch == 1 and b not in onsets:
            lo, hi = max(a, b-round(.24*RATE)), min(n, b+round(.15*RATE))
            tails[lo:hi] = np.sin(np.linspace(0,pi,hi-lo))**2
    echo_send = .19*groups['Dizi']*tails[:,None]+.22*groups['Zither']+.12*groups['Bowed_lead']
    groups['Echo'] = ping_pong(echo_send,.24)
    groups['Valley'] = hall(room+.21*groups['Echo'])
    for delay, gain in ((.145,.095),(.295,.075),(.62,.056),(.86,.037)):
        offset = round(delay*RATE)
        groups['Valley'][offset:] += gain*bandpass(room[:-offset,::-1],190,3300)
    if folder is None:
        return groups
    stems = folder/'stems'
    stems.mkdir(exist_ok=True)
    print('Rendering post-fader stems', flush=True)
    for name,bus in groups.items():
        assert np.max(abs(bus[:end])) > .001 and np.isfinite(bus).all(), name
        sf.write(stems/(name+'.wav'),bus[:end],RATE,subtype='FLOAT')
    return groups


def master(groups, start, end):
    x = low_center(sum(groups.values()))
    x = compress(x,-18,1.55,.032,.19)
    x = .89*np.tanh(1.35*x/.89)
    # K-weighted integrated level plus 4x oversampling. Check Vorbis independently.
    meter = pyln.Meter(RATE)
    integrated = meter.integrated_loudness(x[:end])
    peak = np.max(abs(signal.resample_poly(x[:end],4,1,axis=0)))
    gain = min(10**((-17.8-integrated)/20), .79/peak)
    return x*gain
