"""Bake reviewed RGBA key poses to 30 fps with a local RIFE executable.

No download, service, or runtime dependency. Original poses are retained under
art/animation_keys (ignored by Godot). Black/white paired backgrounds recover
transparent edges after interpolation; the game only reads the baked atlases.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import shutil
import subprocess
import time

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "images/creatures/duel"
FPS = 30
SUBSTEPS = 16


def read_frames(root, spec):
    image = Image.open(root / spec["path"].removeprefix("res://")).convert("RGBA")
    size, columns = spec["size"], spec["columns"]
    return [image.crop(((i % columns)*size, (i // columns)*size,
                        (i % columns+1)*size, (i // columns+1)*size))
            for i in range(spec["frames"])]


def pose_timeline(creature, clip, spec, source, idle):
    if spec["loop"]:
        return source + source[:1], np.linspace(0, spec["duration"], len(source)+1), spec["duration"]
    if clip in ("defeat", "exhausted", "victory"):
        duration = spec["duration"]
        return [idle]+source, [0, duration*.1, duration*.3, duration*.6, duration-1/FPS], duration
    # Hit timing remains model owned. Pose two coincides with the first ordinary
    # hit at 0.2 s; flurry's following poses coincide with its 0.5/0.8 s hits.
    if clip == "hit":
        duration = .4
        times = [0, 1/FPS, .1, .2, .3, duration-1/FPS]
    elif creature == "jinwu_final":
        duration = 2.4 if clip == "ultimate" else 1.2
        times = ([0, .1, .6, 1.2, 1.8, duration-1/FPS] if clip == "ultimate"
                 else [0, 2/FPS, .2, .5, .8, duration-1/FPS])
    else:
        duration = .6
        times = [0, 2/FPS, .2, .3, .4, duration-1/FPS]
    return [idle]+source+[idle], times, duration


def pair_backgrounds(frame):
    size = frame.width
    result = Image.new("RGB", (size*2, size))
    for index, color in enumerate(("black", "white")):
        bg = Image.new("RGBA", frame.size, color)
        bg.alpha_composite(frame)
        result.paste(bg.convert("RGB"), (index*size, 0))
    return result


def recover_alpha(image, size):
    pixels = np.asarray(image.convert("RGB"), dtype=np.float32)/255
    black, white = pixels[:, :size], pixels[:, size:]
    alpha = np.clip(1-np.median(white-black, axis=2), 0, 1)
    rgb = np.clip(black/np.maximum(alpha[:, :, None], 1/255), 0, 1)
    rgba = np.uint8(np.concatenate([rgb, alpha[:, :, None]], axis=2)*255)
    rgba[rgba[:, :, 3] < 4] = 0
    # Inference noise may enter transparent gutters. Preserve the existing
    # atlas safety margin so mipmaps cannot sample neighbouring cells.
    rgba[:2] = 0
    rgba[-2:] = 0
    rgba[:, :2] = 0
    rgba[:, -2:] = 0
    return Image.fromarray(rgba)


def write_scene(creature, clips):
    path = ROOT / "scenes/creatures" / f"{creature}.tscn"
    text = path.read_text(encoding="utf-8")
    # Replace only generated Animation resources; retain node transforms and
    # other scaffold edits, including the established creature display scale.
    for clip, spec in clips.items():
        start = text.index(f'[sub_resource type="Animation" id="anim_{clip}"]')
        end = text.index("\n[", start)
        count, columns = spec["frames"], spec["columns"]
        times = ", ".join(f"{i/FPS:.7f}" for i in range(count))
        transitions = ", ".join("1" for _ in range(count))
        values = ", ".join(str(i) for i in range(count))
        lines = [f'[sub_resource type="Animation" id="anim_{clip}"]',
                 f'resource_name = "{clip}"', f'length = {spec["duration"]}',
                 f'loop_mode = {1 if spec["loop"] else 0}']
        for track, prop, value in [(0, "texture", f'ExtResource("{clip}")'),
                                    (1, "vframes", str(math.ceil(count/columns))),
                                    (2, "hframes", str(columns))]:
            lines.extend([f'tracks/{track}/type = "value"',
                          f'tracks/{track}/path = NodePath("Sprite:{prop}")',
                          f'tracks/{track}/keys = {{"times": PackedFloat32Array(0), "transitions": PackedFloat32Array(1), "update": 1, "values": [{value}]}}'])
        lines.extend(['tracks/3/type = "value"', 'tracks/3/path = NodePath("Sprite:frame")',
                      f'tracks/3/keys = {{"times": PackedFloat32Array({times}), "transitions": PackedFloat32Array({transitions}), "update": 1, "values": [{values}]}}', ''])
        text = text[:start]+"\n".join(lines)+text[end:]
    import re
    text = re.sub(r'^hframes = \d+$', f'hframes = {clips["idle"]["columns"]}', text, flags=re.M)
    text = re.sub(r'^vframes = \d+$', f'vframes = {math.ceil(clips["idle"]["frames"]/clips["idle"]["columns"])}', text, flags=re.M)
    path.write_text(text, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rife", type=Path, required=True)
    parser.add_argument("--source", type=Path, default=ROOT/"art/animation_keys")
    parser.add_argument("--work", type=Path, default=ROOT/"output/animation-30fps/bake")
    args = parser.parse_args()
    exe = args.rife.resolve()
    model = exe.parent/"rife-v4.6"
    if not exe.is_file() or not (model/"flownet.bin").is_file():
        parser.error("Provide an existing RIFE executable and adjacent rife-v4.6 model")
    source = args.source.resolve()
    source_manifest = source/"images/creatures/duel/manifest.json"
    if not source_manifest.exists():
        manifest = json.loads((ASSETS/"manifest.json").read_text(encoding="utf-8"))
        if manifest.get("fps"):
            parser.error("Original key poses are required; refusing to interpolate a baked atlas")
        for clips in manifest["creatures"].values():
            for spec in clips.values():
                target = source/spec["path"].removeprefix("res://")
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ROOT/spec["path"].removeprefix("res://"), target)
        shutil.copy2(ASSETS/"manifest.json", source_manifest)
        (source/".gdignore").write_text("", encoding="utf-8")
    manifest = json.loads(source_manifest.read_text(encoding="utf-8"))
    work = args.work.resolve()
    inputs, outputs = work/"input", work/"inferred"
    inputs.mkdir(parents=True, exist_ok=True)
    outputs.mkdir(exist_ok=True)
    jobs = []
    input_count = 0
    digest = hashlib.sha256()
    for creature, clips in manifest["creatures"].items():
        idle = read_frames(source, clips["idle"])[0]
        for clip, spec in clips.items():
            raw = read_frames(source, spec)
            keys, times, duration = pose_timeline(creature, clip, spec, raw, idle)
            jobs.append((creature, clip, spec, keys, np.asarray(times), duration, input_count))
            for key in keys:
                packed = pair_backgrounds(key)
                digest.update(packed.tobytes())
                packed.save(inputs/f"{input_count:06}.png")
                input_count += 1
    signature = digest.hexdigest()
    cache = work/"signature.txt"
    total = input_count*SUBSTEPS
    if len(list(inputs.glob("*.png"))) != input_count:
        parser.error("Work directory contains older input poses; choose a fresh --work directory")
    if not cache.exists() or cache.read_text() != signature or len(list(outputs.glob("*.png"))) != total:
        print(f"RIFE_START clips={len(jobs)} input_poses={input_count} inferred_samples={total}", flush=True)
        with (work/"rife.log").open("w", encoding="utf-8") as log:
            process = subprocess.Popen([str(exe), "-i", str(inputs), "-o", str(outputs),
                                        "-n", str(total), "-m", str(model), "-g", "0", "-j", "2:2:2"],
                                       stdout=log, stderr=log)
            started = time.monotonic()
            while process.poll() is None:
                time.sleep(5)
                print(f"RIFE_PROGRESS samples={sum(1 for _ in outputs.glob('*.png'))}/{total}", flush=True)
                if time.monotonic()-started > 900:
                    process.kill()
                    process.wait()
                    raise SystemExit(f"RIFE exceeded 15 minutes; see {work/'rife.log'}")
            if process.returncode:
                raise SystemExit(f"RIFE failed ({process.returncode}); see {work/'rife.log'}")
        cache.write_text(signature)
    result = {"version": 2, "fps": FPS, "interpolation": "rife-v4.6-black-white-matte", "creatures": {}}
    previews = work/"previews"
    previews.mkdir(exist_ok=True)
    total_frames = 0
    for creature, clip, spec, keys, times, duration, offset in jobs:
        count = round(duration*FPS)
        frames = []
        for index in range(count):
            at = index/FPS
            segment = int(np.clip(np.searchsorted(times, at, side="right")-1, 0, len(keys)-2))
            fraction = float(np.clip((at-times[segment])/(times[segment+1]-times[segment]), 0, 1))
            substep = round(fraction*SUBSTEPS)
            if substep == 0:
                frame = keys[segment]
            elif substep == SUBSTEPS:
                frame = keys[segment+1]
            else:
                sample = (offset+segment)*SUBSTEPS+substep+1
                frame = recover_alpha(Image.open(outputs/f"{sample:08}.png"), spec["size"])
            frames.append(frame)
        columns = math.ceil(math.sqrt(count))
        size = spec["size"]
        atlas = Image.new("RGBA", (columns*size, math.ceil(count/columns)*size))
        for index, frame in enumerate(frames):
            atlas.alpha_composite(frame, (index % columns*size, index // columns*size))
        atlas.save(ROOT/spec["path"].removeprefix("res://"))
        target = dict(spec, columns=columns, frames=count, duration=duration,
                      fps=FPS, return_to_idle=not spec["loop"] and clip not in ("defeat", "victory", "exhausted"))
        result["creatures"].setdefault(creature, {})[clip] = target
        # Every clip has a contact sheet for silhouette and edge review.
        sheet = Image.new("RGB", (256*6, 280*math.ceil(count/6)), "#263333")
        for index, frame in enumerate(frames):
            thumb = frame.resize((256, 256), Image.Resampling.LANCZOS)
            sheet.paste(thumb, (index % 6*256, index // 6*280), thumb)
            ImageDraw.Draw(sheet).text((index % 6*256+8, index // 6*280+256), f"{index/FPS:.3f}s", fill="white")
        sheet.save(previews/f"{creature}-{clip}.jpg", quality=90)
        total_frames += count
        print(f"BAKED {creature}/{clip} frames={count} fps={FPS}", flush=True)
    for creature, clips in result["creatures"].items():
        write_scene(creature, clips)
    (ASSETS/"manifest.json").write_text(json.dumps(result, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(f"SMOOTH_DUEL_PASS clips={len(jobs)} frames={total_frames} fps={FPS}", flush=True)


if __name__ == "__main__":
    main()
