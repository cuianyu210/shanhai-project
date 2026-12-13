"""Arrange the original Tanggu master against an additive-meter percussion score."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np
from scipy import ndimage, signal
import soundfile as sf


# Pairs: bar lengths, war-drum onsets, pluck/wood replies, all in eighth notes.
SCORE = (
    ((7, 9), (0, 3, 5.5, 9, 12.5, 15.5), (1.5, 4, 7, 10.5, 13.5)),
    ((9, 7), (1.5, 5, 8.5, 11, 14.5), (0, 3, 6.5, 9, 12, 15)),
    ((7, 7), (0, 3.5, 6, 10, 12.5), (2.5, 5, 7.5, 11)),
    ((11, 7), (0.5, 4, 7.5, 10.5, 13.5, 16), (2, 5.5, 9, 11.5, 15)),
    ((9, 9), (0, 2.5, 6, 8.5, 12, 15.5, 17), (1.5, 4.5, 9, 13.5, 16.5)),
    ((7, 9), (0, 3, 6.5, 10.5), (1.5, 5, 8, 11.5)),
    ((9, 7), (1.5, 5.5, 8.5, 12), (0, 3.5, 7, 9.5, 13.5)),
    ((7, 9), (0, 2.5, 5, 6.5, 9.5, 12, 14.5), (1.5, 4.5, 7.5, 11, 13.5, 15.5)),
    ((11, 7), (0, 3.5, 6.5, 9.5, 10.5, 14, 16.5), (2, 5, 8, 11.5, 15.5)),
    ((7, 7), (0.5, 4, 6.5, 10, 12.5), (2, 5, 7.5, 11.5)),
    ((9, 7), (0, 3.5, 8.5, 12.5), (2.5, 5.5, 9.5, 14)),
    ((7, 9), (1.5, 4.5, 9, 12.5, 15), (0, 3, 6, 7.5, 11.5, 14)),
    ((7, 9), (0, 3, 5.5, 8.5, 12, 15.5), (1.5, 4.5, 7, 10.5, 13.5)),
    ((9, 7), (1.5, 5, 8.5), (0, 3, 6.5, 10, 12.5)),
)
INTENSITY = (
    .62, .70, .74, .80, .81, .67, .59, .82, .90, .90, .75, .79, .74, .65,
    .60, .68, .78, .83, .89, .74, .70, .90, 1.0, .98, .89, .78, .74, .58,
)


def tonal_bed(audio):
    # A shared harmonic mask preserves the stereo image while reducing old drums.
    opts = dict(nperseg=2048, noverlap=1792)
    _, _, spectra = signal.stft(audio.T, **opts)
    amplitude = np.sqrt(np.mean(abs(spectra) ** 2, axis=0))
    harmonic = ndimage.median_filter(amplitude, size=(1, 29))
    transient = ndimage.median_filter(amplitude, size=(15, 1))
    mask = .05 + .95 * harmonic**2 / (harmonic**2 + (1.65 * transient)**2 + 1e-14)
    _, bed = signal.istft(spectra * mask, **opts)
    return bed.T[: len(audio)].copy()


def rephrase(bed, old_edges, new_edges, sr):
    """Pitch-preserving overlap-add with local waveform alignment and cyclic tails."""
    hop = sr // 25
    length = new_edges[-1]
    offsets = np.arange(-hop // 2, 3 * hop // 2)
    window = np.hanning(len(offsets)).astype(np.float32)
    mix = np.zeros((length, 2), dtype=np.float32)
    weights = np.zeros(length, dtype=np.float32)
    mono = bed.mean(axis=1)
    choices = np.arange(-sr // 80, sr // 80 + 1, 8)
    centers = np.arange(0, length, hop)
    for center, nominal in zip(centers, np.interp(centers, new_edges, old_edges).astype(int)):
        pos = (center + offsets) % length
        source = nominal + offsets
        align = np.flatnonzero(weights[pos[:hop]] > .12)[::8]
        shift = 0
        if len(align) > 20:
            known = pos[align]
            ref = mix[known].mean(axis=1) / weights[known]
            samples = mono[(source[align] + choices[:, None]) % len(bed)]
            score = samples @ ref / (np.linalg.norm(samples, axis=1) + 1e-6)
            score -= .12 * np.linalg.norm(ref) * (choices / choices[-1])**2
            shift = choices[np.argmax(score)]
        mix[pos] += bed[(source + shift) % len(bed)] * window[:, None]
        weights[pos] += window
    return mix / weights[:, None]


def strike(kind, variant, sr, rng):
    length = {"drum": .66, "wood": .18, "pluck": .52, "bronze": 1.10}[kind]
    t = np.arange(round(sr * length)) / sr
    noise = rng.standard_normal(len(t))
    if kind == "drum":
        phase = 2 * np.pi * ((54 + 5 * variant) * t + 1.15 * (1 - np.exp(-t * 40)))
        wave = (.81 * np.sin(phase) * np.exp(-12*t) + .28 * np.sin(1.81*phase) * np.exp(-25*t)
                + .13 * noise * np.exp(-79*t))
    elif kind == "wood":
        wave = (.65 * np.sin(2*np.pi*(880 + 39*variant)*t) * np.exp(-52*t)
                + .24 * noise * np.exp(-110*t))
    elif kind == "bronze":
        wave = sum(np.sin(2*np.pi*f*t) * np.exp(-d*t) for f, d in
                   ((220, 4), (353, 5), (582, 6), (1020, 9), (1657, 14)))
    else:
        f = 293.665 * 2 ** (variant / 12)
        wave = sum(np.sin(2*np.pi*f*k*(1+.00045*k*k)*t) * np.exp(-(8+2.2*k)*t) / k**.78
                   for k in range(1, 9)) + .09 * noise * np.exp(-180*t)
    wave *= np.minimum(t / .003, 1) * np.minimum((length-t) / .038, 1)
    return (wave / np.max(abs(wave))).astype(np.float32)


def arrange(audio, sr):
    rng = np.random.default_rng(20261213)
    # The second pass shifts the meter sequence relative to the melody.
    score = SCORE + SCORE[2:] + SCORE[:2]
    eighth = len(audio) / (len(score) * 16 * sr)
    units = np.r_[0, np.cumsum([sum(bars) for bars, _, _ in score])]
    edges = np.rint(units * eighth * sr).astype(int)
    old_edges = np.linspace(0, len(audio), len(edges))
    print("Reducing the old pulse and rephrasing the melodic bed", flush=True)
    bed = rephrase(tonal_bed(audio), old_edges, edges, sr)
    hp = signal.butter(2, 43, fs=sr, btype="highpass", output="sos")
    bed = signal.sosfilt(hp, np.concatenate((bed[-sr:], bed)), axis=0)[sr:].astype(np.float32)
    bed *= .110 / np.sqrt(np.mean(bed**2))
    accents = np.zeros_like(bed)
    events = []
    plucks = (0, 7, 12, 7, 3, 0, -5)
    palette = {(kind, v): strike(kind, v, sr, rng) for kind, variants in
               (("drum", range(4)), ("wood", range(4)), ("bronze", (0,)), ("pluck", plucks))
               for v in variants}

    def add(kind, variant, i, sub, gain, pan, jitter=0):
        pos = round(((units[i] + sub) * eighth + jitter) * sr)
        wave = palette[kind, variant] * gain
        channel = np.sqrt([(1-pan)/2, (1+pan)/2])
        accents[(pos + np.arange(len(wave))) % len(bed)] += wave[:, None] * channel
        events.append(dict(cell=i, eighth=sub, seconds=pos/sr, sound=kind, gain=gain))

    print("Layering drums, bronze and offbeat replies", flush=True)
    for i, ((bars, drums, replies), energy) in enumerate(zip(score, INTENSITY, strict=True)):
        for j, sub in enumerate(drums):
            emphasis = 1 if j == 0 or sub % 2 else .68
            jitter = rng.uniform(-.010, .010) if sub else 0
            add("drum", (i+3*j)%4, i, sub, .44*energy*emphasis, .14*(-1)**j, jitter)
            if energy > .86 and j % 3 == 1:
                add("wood", j%4, i, sub-.25, .080*energy, -.48)
        for j, sub in enumerate(replies):
            add("pluck", plucks[(i+2*j)%len(plucks)], i, sub,
                (.14 if j%3 == 0 else .095)*energy, .50*(-1)**(i+j))
            if (i+j)%3 == 0:
                add("wood", (i+j)%4, i, sub+.25, .092*energy, .52*(-1)**j)
        if i in (3, 7, 16, 21, 23, 26):
            add("bronze", 0, i, bars[0]-.5, .16*energy, .19)
    for delay, level in ((.027, .12), (.051, .09), (.094, .06), (.151, .035)):
        accents += np.roll(accents[:, ::-1], round(delay*sr), axis=0) * level
    mix = bed + accents
    mix -= mix.mean(axis=0)
    # Same approximate RMS as the original, with soft headroom for its peaks.
    mix = .82 * np.tanh(1.27 * mix / .82)
    return mix, score, eighth, events


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--ffmpeg", required=True, type=Path)
    parser.add_argument("--work-dir", required=True, type=Path)
    args = parser.parse_args()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    audio, sr = sf.read(args.source, dtype="float32", always_2d=True)
    if audio.shape[1] != 2 or not 110 <= len(audio) / sr <= 114:
        raise ValueError("Expected the original stereo Tanggu master")
    mix, score, eighth, events = arrange(audio, sr)
    master = args.work_dir / "tanggu_battle.flac"
    ogg = args.work_dir / "tanggu_battle.ogg"
    sf.write(master, mix, sr, subtype="PCM_24")
    subprocess.run([str(args.ffmpeg), "-y", "-loglevel", "error", "-i", str(master),
                    "-c:a", "libvorbis", "-q:a", "6", str(ogg)], check=True)
    decoded, rate = sf.read(ogg, always_2d=True)
    boundary = float(np.max(abs(decoded[0] - decoded[-1])))
    typical = float(np.percentile(abs(np.diff(decoded, axis=0)), 99.9))
    assert decoded.shape == mix.shape and rate == sr and np.isfinite(decoded).all()
    assert np.max(abs(decoded)) < .99 and boundary < .03, (boundary, typical)
    drums = [event for event in events if event["sound"] == "drum"]
    displaced = sum(event["eighth"] % 2 != 0 for event in drums)
    assert 2 * displaced > len(drums)
    sf.write(args.work_dir / "tanggu_battle_preview.wav",
             np.concatenate((decoded[-12*sr:], decoded[:16*sr])), sr, subtype="PCM_16")
    record = dict(
        authoring_script="tools/rearrange_battle_music.py",
        source_sha256=hashlib.sha256(args.source.read_bytes()).hexdigest(),
        runtime_sha256=hashlib.sha256(ogg.read_bytes()).hexdigest(),
        meters_eighths=[bars for bars, _, _ in score], eighth_seconds=eighth,
        drum_hits=len(drums), drum_hits_away_from_cell_quarters=displaced,
        seconds=len(decoded)/sr, sample_rate=sr, boundary_jump=boundary,
        within_track_99_9_percentile_jump=typical,
        peak=float(np.max(abs(decoded))), rms=float(np.sqrt(np.mean(decoded**2))),
    )
    (args.work_dir / "arrangement.json").write_text(json.dumps(record, indent=2)+"\n", encoding="utf-8")
    (args.work_dir / "rhythm-events.json").write_text(json.dumps(events, indent=2)+"\n", encoding="utf-8")
    print("TANGGU_REARRANGEMENT_PASS", json.dumps(record), flush=True)


if __name__ == "__main__":
    main()
