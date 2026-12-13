"""Find a matching phrase return in a complete ACE-Step render and master its loop."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np
from scipy import ndimage, signal
import soundfile as sf


def features(audio, sr):
    hop = sr // 50
    freq, _, spec = signal.stft(audio.mean(axis=1), sr, nperseg=4096, noverlap=4096-hop)
    power = abs(spec)
    harmonic = ndimage.median_filter(power, size=(1, 15))
    bands = np.searchsorted(freq, (45, 165, 600, 2700, 9000))
    levels = np.stack([np.linalg.norm(power[a:b], axis=0) for a, b in zip(bands, bands[1:])])
    flux = np.maximum(0, np.diff(np.log1p(500 * levels), prepend=0, axis=-1)).sum(axis=0)
    chroma = np.zeros((12, len(flux)))
    bins = np.flatnonzero((freq > 110) & (freq < 2800))
    midi = np.rint(69 + 12 * np.log2(freq[bins] / 440)).astype(int)
    np.add.at(chroma, midi % 12, harmonic[bins]**1.6)
    return chroma, levels, flux


def rhythm_profile(levels, flux):
    # Coincident transients are a proxy for density, not a separator or listening test.
    def strikes(envelope):
        slope = np.diff(np.log1p(500 * envelope), prepend=0)
        return signal.find_peaks(slope, distance=7, prominence=np.quantile(slope, .93))[0]

    low = strikes(levels[0])
    high = strikes(np.linalg.norm(levels[2:], axis=0))
    simultaneous = np.count_nonzero(np.any(abs(low[:, None] - high) <= 2, axis=1))
    peaks, _ = signal.find_peaks(flux, distance=7, prominence=np.quantile(flux, .72))
    pulse = np.zeros_like(flux)
    pulse[peaks] = np.minimum(flux[peaks], np.quantile(flux[peaks], .95))
    pulse = ndimage.gaussian_filter1d(pulse, 1.5)
    pulse -= pulse.mean()
    corr = signal.correlate(pulse, pulse, method="fft")[len(pulse)-1:]
    corr /= max(corr[0], 1e-12)
    return {"coincident_attacks_per_second": simultaneous / (len(flux) / 50),
            "attacks_per_second": len(peaks) / (len(flux) / 50),
            "short_pulse_correlation": float(np.max(corr[16:41])),
            "bar_scale_correlation": float(np.max(corr[55:125]))}


def find_loop(chroma, levels, flux, frames):
    # Compare the approach and release of a recurring phrase in the same take.
    # A two-sided pitch-class match discourages crossfading different harmonies.
    median_levels = ndimage.uniform_filter1d(levels, size=23, axis=1)
    envelope = np.log(np.maximum(median_levels, .00012))
    onset = ndimage.gaussian_filter1d(flux, 2)
    smooth = ndimage.uniform_filter1d(chroma, size=17, axis=1)
    pitch = smooth / np.maximum(np.linalg.norm(smooth, axis=0), 1e-10)
    offsets = np.array([-28, -21, -14, -7, 0, 7, 14, 21, 28])
    ends = np.arange(50 * 91, frames - 40)
    choices = []
    for start in range(45, min(600, frames - 50 * 90 - 40)):
        end = ends[ends > start + 50 * 90]
        if len(end) == 0:
            continue
        a = start + offsets
        b = end[:, None] + offsets
        harmony = (pitch[:, a][:, None, :] * pitch[:, b]).sum(axis=0).mean(axis=1)
        dynamics = np.abs(envelope[:, a][:, None, :] - envelope[:, b]).mean(axis=(0, 2))
        score = 1 - harmony + .29 * dynamics + .16 * (onset[start] + onset[end])
        score += .005 * abs(end - start - 50 * 96) / 50
        pick = np.argmin(score)
        choices.append((float(score[pick]), int(start), int(end[pick]), float(harmony[pick])))
    return min(choices)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=int, choices=(1, 2, 3))
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--ffmpeg", type=Path, required=True)
    args = parser.parse_args()
    folder = args.work_dir.resolve()
    for metadata in sorted(folder.glob("candidate_*/result.json")):
        if args.candidate and metadata.parent.name != f"candidate_{args.candidate}":
            continue
        entry = json.loads(metadata.read_text(encoding="utf-8"))
        source = Path(entry["audios"][0]["path"])
        audio, rate = sf.read(source, dtype="float32", always_2d=True)
        if rate != 48000 or audio.shape[1] != 2 or not 92 <= len(audio)/rate <= 125:
            raise ValueError(f"Unexpected ensemble source format: {source}")
        pitch, levels, flux = features(audio, rate)
        score, begin, finish, harmony = find_loop(pitch, levels, flux, len(audio)//(rate//50))
        hop = rate // 50
        begin, finish = begin * hop, finish * hop
        # Move both edges together to a quiet, low-slope stereo sample within 30 ms.
        radius = round(.03 * rate)
        local = audio[begin-radius-1:begin+radius+1]
        cost = np.max(abs(local[1:]), axis=1) + 4 * np.max(abs(np.diff(local, axis=0)), axis=1)
        delta = int(np.argmin(cost)) - radius
        begin += delta
        finish += delta
        blend = round(.56 * rate)
        mix = audio[begin:finish].copy()
        fade = np.sin(np.linspace(0, np.pi/2, blend, endpoint=False))[:, None]**2
        mix[-blend:] = mix[-blend:] * (1-fade) + audio[begin-blend:begin] * fade
        mix -= mix.mean(axis=0)
        mix *= min(.132 / np.sqrt(np.mean(mix**2)), .77 / np.max(abs(mix)))
        name = metadata.parent.name + "_loop"
        master, ogg = folder / (name + ".flac"), folder / (name + ".ogg")
        sf.write(master, mix, rate, subtype="PCM_24")
        subprocess.run([str(args.ffmpeg.resolve()), "-y", "-loglevel", "error", "-i", str(master),
                        "-c:a", "libvorbis", "-q:a", "6", str(ogg)], check=True)
        decoded, sr = sf.read(ogg, dtype="float32", always_2d=True)
        assert sr == rate and decoded.shape == mix.shape and np.isfinite(decoded).all()
        boundary = float(np.max(abs(decoded[-1] - decoded[0])))
        peak = float(np.max(abs(decoded)))
        assert peak < .99 and boundary < .03, (peak, boundary)
        _, levels, flux = features(decoded, sr)
        record = {"seed": entry["seed"], "caption": entry["caption"], "generation": entry["generation"],
                  "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                  "runtime_sha256": hashlib.sha256(ogg.read_bytes()).hexdigest(),
                  "start_seconds": begin / sr, "seconds": len(decoded) / sr, "blend_seconds": blend / sr,
                  "sample_rate": sr, "peak": peak, "rms": float(np.sqrt(np.mean(decoded**2))),
                  "boundary_jump": boundary, "loop_score": score, "loop_chroma_similarity": harmony,
                  "rhythm_observation": rhythm_profile(levels, flux)}
        (folder / (name + ".json")).write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        sf.write(folder / (name + "_preview.wav"), np.concatenate((decoded[-16*sr:], decoded[:20*sr])),
                 sr, subtype="PCM_16")
        print(name, json.dumps({k: v for k, v in record.items() if k != "caption"}), flush=True)


if __name__ == "__main__":
    main()
