"""Offline audio authoring with ACE-Step 1.5 / EzAudio. Runtime needs only assets.

Run in the external authoring venv. Model repositories and checkpoints stay outside
this checkout. Each mode saves resumable source renders and metadata to --work-dir.
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[1]
CAPTION = (
    "Instrumental Chinese mythological boss battle in Tanggu beneath the Fusang sun tree. "
    "Tense D minor pentatonic dizi and erhu motifs, guzheng and pipa ostinatos, deep Chinese "
    "war drums, urgent orchestral strings, low brass. Powerful cinematic game combat, "
    "restrained distorted guitar accents at climax, clear melodic identity, steady 120 BPM "
    "4/4 groove, evolving intensity then return to opening motif, continuous battle underscore."
)
ENSEMBLE_CAPTIONS = (
    "Sparse Chinese chamber orchestra boss music, mythic Tanggu under the Fusang tree, "
    "dark and intense. One exposed pipa plays a short angular pentatonic theme in uneven "
    "groups of two, two and three. Low bowed strings hold long open fifths and leave room "
    "for the pipa. One deep tanggu and wooden rim answer only at the ends of melodic "
    "gestures. Late accents, broken pulse, unexpected silences, progressive odd-meter "
    "instrumental underscore. Clean, dry, separated instruments; no drum kit, no vocals, "
    "no continuous strumming, no competing lead. Brief dark string swell, then return to the main theme.",
    "Instrumental boss score, Chinese myth and progressive chamber music, dark seven-eight "
    "groove of 3+2+2, staggered accents and displaced drum fills. A single breathy low dizi "
    "carries the main melody in clear short phrases, with pipa answering only in flute rests. "
    "Low cellos sustain a quiet pedal, no repeating bass line. A single muted ritual drum is "
    "part of the same rhythm as the lead with silence between phrases. Close clear balanced "
    "recording, light room ambience, tense and agile rather than bombastic. Return to the "
    "same dizi figure over the same low pedal at the end. No choir, no rock drum kit, no guitar.",
    "Tanggu boss fight underscore, instrumental Chinese chamber music and dark neoclassical "
    "strings. Restless compound three with uneven short-long accents, syncopated pipa lead "
    "and gaps, low sustained bowed strings, one restrained tanggu answering the pipa in its "
    "rests. A short passage of low dizi replaces the pipa lead, never playing over it. "
    "Leave air between attacks, no steady kick or cymbal pattern, no dense percussion, "
    "no counterpoint. Dark spacious mix, gradually build energy and return to the recurring opening figure.",
)
CUES = {
    "hit": (
        0.24,
        "A single sharp powerful beast claw slash, fast cutting air swoosh and dry organic impact, isolated game sound effect, no music",
    ),
    "guard": (
        0.65,
        "A magical jade shield blocks a strike, solid resonant stone impact with a short bright crystalline shimmer, isolated sound effect",
    ),
    "heavy": (
        0.7,
        "A massive mythical beast slams a stone floor, powerful deep impact with crunchy rock fragments and short sub bass tail, isolated game sound effect",
    ),
    "charge": (
        1.3,
        "Ancient jade magic gathering energy, rising airy wind and resonant glass harmonics, focused short crescendo, isolated sound effect no music",
    ),
    "ultimate": (
        1.7,
        "A gigantic mythical beast unleashes a devastating shockwave, explosive thunder impact and roaring wind with deep sub bass, isolated sound effect no music",
    ),
    "tail": (
        0.4,
        "A huge furred beast tail whipping rapidly through the air and hitting stone, broad fast swish with a weighty dry impact, isolated sound effect",
    ),
    "horn": (
        0.45,
        "A heavy horned beast charges and strikes armor, hard low impact and cracking stone with a short air rush, isolated sound effect no music",
    ),
    "cry": (
        1.1,
        "One fierce mythical bird screech, metallic avian roar with wind, powerful short creature call, isolated sound effect no music",
    ),
    "evolution": (
        2.0,
        "Ancient creature transforming in jade magic, deep rising resonant roar, crystalline energy and swelling wind, isolated cinematic sound effect no music",
    ),
    "combo": (
        0.7,
        "A short triumphant ancient bronze gong strike with jade crystal chimes and a fast wind flourish, isolated game notification sound effect",
    ),
}


def record(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding="utf-8")


def bgm(args):
    sys.path.insert(0, str(args.ace_root))
    os.chdir(args.ace_root)
    import torch

    torch.set_num_threads(6)
    # The selected XL replaces the default turbo DiT. Load only used components.
    import acestep.model_downloader as downloader
    from acestep.handler import AceStepHandler
    from acestep.inference import GenerationConfig, GenerationParams, generate_music
    from acestep.llm_inference import LLMHandler

    downloader.MAIN_MODEL_COMPONENTS = [
        "vae",
        "Qwen3-Embedding-0.6B",
        "acestep-5Hz-lm-1.7B",
    ]
    dit = AceStepHandler()
    status, ok = dit.initialize_service(
        str(args.ace_root),
        "acestep-v15-xl-sft",
        device="cuda",
        offload_to_cpu=True,
        offload_dit_to_cpu=True,
        use_flash_attention=False,
        compile_model=False,
    )
    print(status, flush=True)
    if not ok:
        raise RuntimeError(status)
    lm = LLMHandler()
    status, ok = lm.initialize(
        str(args.ace_root / "checkpoints"),
        "acestep-5Hz-lm-1.7B",
        backend="pt",
        device="cuda",
        offload_to_cpu=True,
    )
    print(status, flush=True)
    if not ok:
        raise RuntimeError(status)
    ensemble = args.mode == "bgm-ensemble"
    variants = (
        [(2026121311 + i, text, "3" if i == 2 else "", 108, 35) for i, text in enumerate(ENSEMBLE_CAPTIONS)]
        if ensemble else [(seed, CAPTION, "4", 128, 50) for seed in range(2026121201, 2026121205)]
    )
    for index, (seed, caption, meter, duration, steps) in enumerate(variants):
        folder = args.work_dir / f"candidate_{index + 1}"
        folder.mkdir(exist_ok=True)
        if (folder / "result.json").exists():
            continue
        params = GenerationParams(
            caption=caption,
            lyrics="[Instrumental]",
            instrumental=True,
            bpm=None if ensemble else 120,
            keyscale="D minor",
            timesignature=meter,
            duration=duration,
            inference_steps=steps,
            guidance_scale=7.0,
            seed=seed,
            thinking=True,
            use_cot_caption=False,
            use_cot_metas=False,
            use_cot_language=False,
        )
        config = GenerationConfig(
            batch_size=1, use_random_seed=False, seeds=[seed], audio_format="flac"
        )
        result = generate_music(dit, lm, params, config, save_dir=str(folder))
        if not result.success:
            raise RuntimeError(result.error)
        record(
            folder / "result.json",
            {
                "seed": seed,
                "caption": caption,
                "generation": {"duration": duration, "timesignature": meter, "inference_steps": steps},
                "audios": [{"path": item["path"]} for item in result.audios],
            },
        )
        print("BGM_CANDIDATE_OK", index + 1, flush=True)


def sfx(args):
    import numpy as np
    import soundfile as sf
    import torch

    torch.set_num_threads(6)
    sys.path.insert(0, str(args.ez_root))
    os.chdir(args.ez_root)
    # Use the downloaded, unmodified T5 checkpoint through the local model path.
    import yaml

    config_path = args.ez_root / "ckpts/ezaudio-xl.yml"
    original = config_path.read_text(encoding="utf-8")
    config = yaml.safe_load(original)
    config["text_encoder"]["model"] = str(args.ez_root.parent / "flan-t5-xl")
    from api import ezaudio

    local_config = args.work_dir / "ezaudio-local.yml"
    local_config.write_text(yaml.safe_dump(config), encoding="utf-8")
    ezaudio.configs["s3_xl"]["config"] = str(local_config)
    model = ezaudio.EzAudio("s3_xl", device="cpu")
    model.device = "cuda"
    model.text_encoder.to(device="cuda", dtype=torch.bfloat16)
    model.unet.to(device="cuda", dtype=torch.bfloat16)
    model.autoencoder.to(device="cuda", dtype=torch.bfloat16)
    model.autoencoder.register_forward_hook(
        lambda module, inputs, output: output.float()
    )
    for index, (name, (duration, prompt)) in enumerate(CUES.items()):
        count = 3 if name in ("hit", "heavy", "tail", "horn") else 1
        for variant in range(count):
            suffix = "" if variant == 0 else f"_{variant + 1}"
            target = args.work_dir / f"{name}{suffix}_raw.wav"
            if target.exists():
                continue
            seed = 612120 + index * 10 + variant
            with torch.inference_mode(), torch.autocast("cuda", dtype=torch.bfloat16):
                sr, audio = model.generate_audio(
                    prompt,
                    length=6,
                    ddim_steps=100,
                    random_seed=seed,
                    guidance_scale=5,
                    guidance_rescale=0.75,
                )
            audio = np.asarray(audio, dtype=np.float32)
            audio *= 0.85 / max(float(np.max(np.abs(audio))), 1e-8)
            sf.write(target, audio, sr, subtype="PCM_24")
            record(
                target.with_suffix(".json"),
                {
                    "model": "OpenSound/EzAudio s3_xl",
                    "seed": seed,
                    "prompt": prompt,
                    "target_duration": duration,
                },
            )
            print("SFX_SOURCE_OK", name, variant + 1, flush=True)


def master_sfx(args):
    import numpy as np
    import soundfile as sf
    from scipy.signal import butter, resample_poly, sosfilt

    target_dir = ROOT / "audio/feedback"
    target_dir.mkdir(parents=True, exist_ok=True)
    for raw in sorted(args.work_dir.glob("*_raw.wav")):
        name = raw.stem.removesuffix("_raw")
        family = name.split("_")[0]
        duration = CUES[family][0]
        audio, sr = sf.read(raw)
        if audio.ndim > 1:
            audio = audio.mean(axis=1)
        # Locate the strongest attack onset, preserving a short pre-transient.
        window = max(1, sr // 100)
        power = np.convolve(audio * audio, np.ones(window) / window, mode="same")
        onset = np.maximum(0, power[window:] - power[:-window])
        start = max(0, int(np.argmax(onset)) - sr // 80)
        length = int(duration * sr)
        audio = np.pad(
            audio[start : start + length], (0, max(0, length - len(audio[start:])))
        )
        audio = sosfilt(butter(2, 45, "highpass", fs=sr, output="sos"), audio)
        audio = resample_poly(audio, 48000, sr)
        t = np.arange(len(audio)) / 48000
        # A compact physical transient makes the generated layer responsive.
        f = 74 if family in ("heavy", "ultimate", "horn") else 160
        transient = np.sin(2 * np.pi * f * t * (1 - 0.12 * t)) * np.exp(-t * 35)
        audio += transient * 0.12
        audio[:240] *= np.linspace(0, 1, 240)
        tail = min(len(audio) // 3, 4800)
        audio[-tail:] *= np.linspace(1, 0, tail) ** 1.5
        audio -= np.linspace(audio[0], audio[-1], len(audio))
        audio *= 0.70 / max(np.max(np.abs(audio)), 1e-8)
        sf.write(target_dir / f"{name}.wav", audio, 48000, subtype="PCM_16")
    # Deterministic resonant jade UI tones, with no model latency or noisy tails.
    for name, pitches, duration in [
        ("submit", [1046.5, 1569.75, 2630.0], 0.14),
        ("cancel", [523.25, 698.46, 1039.0], 0.12),
        ("status", [783.99, 1175.98, 2093.0], 0.32),
    ]:
        t = np.arange(round(48000 * duration)) / 48000
        audio = sum(
            np.sin(2 * np.pi * f * t) * np.exp(-t * (24 + i * 15)) / (i + 1)
            for i, f in enumerate(pitches)
        )
        audio *= np.minimum(t / 0.003, 1) * np.minimum((duration - t) / 0.025, 1)
        audio *= 0.5 / max(np.max(np.abs(audio)), 1e-8)
        sf.write(target_dir / f"{name}.wav", audio, 48000, subtype="PCM_16")
    print("SFX_MASTER_OK", flush=True)


def master_bgm(args):
    import librosa
    import numpy as np
    import soundfile as sf

    results = []
    for meta in sorted(args.work_dir.glob("candidate_*/result.json")):
        info = json.loads(meta.read_text(encoding="utf-8"))
        source = Path(info["audios"][0]["path"])
        audio, sr = sf.read(source, always_2d=True)
        mono = audio.mean(axis=1)
        tempo, beats = librosa.beat.beat_track(
            y=mono[::3], sr=sr // 3, start_bpm=120, hop_length=128, trim=False
        )
        beat_samples = np.rint(
            librosa.frames_to_time(beats, sr=sr // 3, hop_length=128) * sr
        ).astype(int)
        if len(beat_samples) < 200:
            raise ValueError(f"Too few stable beats in {source}")
        # Fit the global pulse without forcing a nominal tempo onto generated music.
        period = np.polyfit(np.arange(len(beat_samples)), beat_samples / sr, 1)[0]
        tempo = 60 / period
        choices = []
        for bars in [56, 52, 48]:
            span = bars * 4
            for i in range(8, len(beat_samples) - span - 2):
                start, end = int(beat_samples[i]), int(beat_samples[i + span])
                length = end - start
                if not 90 <= length / sr <= 120:
                    continue
                blend = min(
                    start - int(beat_samples[i - 4]),
                    end - int(beat_samples[i + span - 4]),
                )
                a, b = audio[start - blend : start], audio[end - blend : end]
                rms_a, rms_b = np.sqrt(np.mean(a * a)), np.sqrt(np.mean(b * b))
                spectrum_a = np.abs(np.fft.rfft(a.mean(axis=1)[::8]))
                spectrum_b = np.abs(np.fft.rfft(b.mean(axis=1)[::8]))
                similarity = np.dot(spectrum_a, spectrum_b) / max(
                    np.linalg.norm(spectrum_a) * np.linalg.norm(spectrum_b), 1e-9
                )
                score = (1 - similarity) + abs(np.log((rms_a + 1e-6) / (rms_b + 1e-6)))
                choices.append((float(score), start, length, blend))
            if choices:
                break
        score, start, length, blend = min(choices)
        loop = audio[start : start + length].copy()
        # Smooth complementary weights avoid a correlated-signal gain bump.
        fade = (0.5 - 0.5 * np.cos(np.linspace(0, np.pi, blend)))[:, None]
        loop[-blend:] = loop[-blend:] * (1 - fade) + audio[start - blend : start] * fade
        loop -= loop.mean(axis=0)
        rms = np.sqrt(np.mean(loop * loop))
        gain = min(0.13 / max(rms, 1e-8), 0.78 / max(np.max(np.abs(loop)), 1e-8))
        loop *= gain
        path = args.work_dir / (meta.parent.name + "_loop.flac")
        sf.write(path, loop, sr, subtype="PCM_24")
        results.append(
            {
                "path": str(path),
                "source": str(source),
                "seed": info["seed"],
                "score": score,
                "tempo": tempo,
                "start_seconds": start / sr,
                "duration": len(loop) / sr,
                "blend_seconds": blend / sr,
            }
        )
    chosen = min(results, key=lambda item: item["score"])
    audio, sr = sf.read(chosen["path"], always_2d=True)
    target = ROOT / "audio/music"
    target.mkdir(parents=True, exist_ok=True)
    master = ROOT / "art/audio"
    master.mkdir(parents=True, exist_ok=True)
    (master / ".gdignore").touch()
    sf.write(master / "tanggu_battle.flac", audio, sr, subtype="PCM_24")
    ffmpeg = (
        ROOT
        / "output/animation-deps/imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe"
    )
    subprocess.run(
        [
            str(ffmpeg),
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            str(master / "tanggu_battle.flac"),
            "-c:a",
            "libvorbis",
            "-q:a",
            "6",
            str(target / "tanggu_battle.ogg"),
        ],
        check=True,
    )
    record(
        args.work_dir / "selection.json",
        {
            "candidates": results,
            "selected": chosen,
            "selection_method": "beat alignment, boundary spectrum and loudness continuity; subjective audition pending",
        },
    )
    print("BGM_MASTER_OK", json.dumps(chosen), flush=True)


def verify(args):
    import numpy as np
    import soundfile as sf

    path = ROOT / f"audio/music/tanggu_{args.arrangement}.ogg"
    audio, sr = sf.read(path, always_2d=True)
    assert 90 <= len(audio) / sr <= 125
    assert audio.shape[1] == 2 and np.isfinite(audio).all()
    assert np.max(np.abs(audio)) < 0.99
    loop_sample = round(args.loop_start * sr)
    assert 0 <= loop_sample < len(audio)
    loop = audio[loop_sample:]
    boundary = float(np.max(np.abs(loop[0] - loop[-1])))
    typical = float(np.percentile(np.abs(np.diff(audio, axis=0)), 99.9))
    assert boundary < max(0.03, typical * 2), (boundary, typical)
    # Decode and concatenate actual runtime audio for five-cycle inspection.
    sf.write(
        args.work_dir / "five_loops.flac",
        np.concatenate((audio[:loop_sample], np.tile(loop, (5, 1)))), sr, subtype="PCM_16"
    )
    sounds = []
    for path in sorted((ROOT / "audio/feedback").glob("*.wav")):
        data, rate = sf.read(path)
        assert rate == 48000 and data.ndim == 1
        assert np.isfinite(data).all() and np.max(np.abs(data)) < 0.99
        assert abs(data[0]) < 0.01 and abs(data[-1]) < 0.01
        sounds.append(
            {
                "file": path.name,
                "sample_rate": rate,
                "duration": len(data) / rate,
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            }
        )
    assert len(sounds) == 21, "All cue families and attack variations must be exported"
    report = {
        "music_seconds": len(audio) / sr,
        "loop_start_seconds": loop_sample / sr,
        "loop_seconds": len(loop) / sr,
        "sample_rate": sr,
        "boundary_jump": boundary,
        "within_track_99_9_percentile_jump": typical,
        "repeat_cycles": 5,
        "sfx": sounds,
    }
    record(args.work_dir / "validation.json", report)
    if not args.record_legacy_provenance:
        print("AUDIO_ASSETS_PASS", json.dumps(report), flush=True)
        return
    if args.arrangement != "battle" or loop_sample or report["music_seconds"] != 111.992:
        raise ValueError("Legacy provenance applies only to the original 111.992-second master")
    selection = json.loads(
        (args.work_dir / "selection.json").read_text(encoding="utf-8")
    )
    selected = {
        key: value
        for key, value in selection["selected"].items()
        if key not in ("path", "source")
    }
    sources = [
        json.loads(path.read_text(encoding="utf-8"))
        | {"asset": path.stem.removesuffix("_raw")}
        for path in sorted(args.work_dir.glob("*_raw.json"))
    ]
    record(
        ROOT / "art/audio/provenance.json",
        {
            "music_model": "ACE-Step/acestep-v15-xl-sft",
            "caption": CAPTION,
            "selection": selected,
            "sfx_model": "OpenSound/EzAudio s3_xl",
            "sfx_sources": sources,
            "runtime_music_sha256": hashlib.sha256(
                (ROOT / "audio/music/tanggu_battle.ogg").read_bytes()
            ).hexdigest(),
            "validation": report,
        },
    )
    print("AUDIO_ASSETS_PASS", json.dumps(report), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "mode", choices=["bgm", "bgm-ensemble", "sfx", "master-sfx", "master-bgm", "verify"]
    )
    parser.add_argument(
        "--ace-root",
        type=Path,
        default=Path("D:/GodotCode/audio-authoring/ACE-Step-1.5"),
    )
    parser.add_argument(
        "--ez-root", type=Path, default=Path("D:/GodotCode/audio-authoring/EzAudio")
    )
    parser.add_argument("--work-dir", type=Path)
    parser.add_argument("--arrangement", choices=("battle", "wind", "ember"), default="battle")
    parser.add_argument("--loop-start", type=float, default=0., help="With verify, loop offset in seconds")
    parser.add_argument(
        "--record-legacy-provenance", action="store_true",
        help="With verify, record provenance for the archived ACE-Step mix only",
    )
    args = parser.parse_args()
    if args.work_dir is None:
        args.work_dir = ROOT / "output/audio-review"
        if args.mode == "bgm-ensemble":
            args.work_dir /= "ensemble"
    args.work_dir = args.work_dir.resolve()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    globals()["bgm" if args.mode == "bgm-ensemble" else args.mode.replace("-", "_")](args)


if __name__ == "__main__":
    main()
