"""Isolate the existing calligraphy from the painted app icon for Godot's boot frame."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFont

branding = Path(__file__).resolve().parents[1] / 'images/branding'
source = Image.open(branding / 'shanhai.png').convert('RGB')
# Keep the brush tips, but omit the suns, branches and sea foam around the lettering.
region = Image.new('L', source.size)
ImageDraw.Draw(region).polygon([
    (14, 550), (125, 447), (246, 409), (250, 320), (169, 228), (240, 233),
    (394, 351), (388, 395), (534, 488), (571, 378), (552, 308), (697, 358),
    (720, 270), (750, 258), (779, 265), (801, 320), (797, 361), (885, 334),
    (942, 346), (980, 372), (980, 577), (1004, 581), (920, 607),
    (865, 703), (735, 763), (565, 840), (527, 821), (558, 740), (689, 679),
    (720, 633), (548, 696), (516, 622), (390, 693), (196, 743), (216, 669),
    (55, 706), (15, 643)
], fill=255)
rgb = np.asarray(source, dtype=np.float32)
r, g, b = rgb.transpose(2, 0, 1)
opacity = np.clip((g - 78) / 50, 0, 1) * np.clip((r - b) / 16, 0, 1)
alpha = np.asarray(region) * opacity
mark = Image.fromarray((rgb * (alpha / 255)[:, :, None]).astype('uint8'))
canvas = Image.new('RGB', (1600, 900))
canvas.paste(mark.crop((0, 224, 1024, 848)).resize((512, 312), Image.Resampling.LANCZOS), (544, 234))

# Draw the lower signature with tapered strokes at 4x resolution.
mask = Image.new('L', (2048, 704))
pen = ImageDraw.Draw(mask)
face = ImageFont.truetype('C:/Windows/Fonts/FRSCRIPT.TTF', 496)
pen.text((1024, 348), 'Project', font=face, anchor='mm', fill=255, stroke_width=1)


def stroke(points, widths):
    t = np.linspace(0, 1, 96)
    basis = np.stack([(1-t)**3, 3*t*(1-t)**2, 3*t*t*(1-t), t**3], axis=1)
    curve = basis @ np.array(points).reshape(4, 2)
    normal = np.gradient(curve, axis=0)[:, ::-1] * [1, -1]
    normal /= np.linalg.norm(normal, axis=1, keepdims=True).clip(0.01)
    delta = normal * (basis @ widths)[:, None] / 2
    shape = np.concatenate([curve + delta, (curve - delta)[::-1]])
    pen.polygon([tuple(p) for p in (shape + [256, 12]) * 4], fill=255)


# A swept entry into P, an open loop under j and a long rising exit from t.
stroke([-74, 39, -98, 59, -184, 3, -184, 44], [0, 3, 7, 2])
stroke([-184, 44, -184, 61, -150, 54, -164, 39], [2, 2, 5, 0])
stroke([17, 112, 19, 164, -68, 151, -34, 126], [5, 3, 5, 1])
stroke([-34, 126, 3, 101, 107, 158, 165, 99], [1, 3, 6, 0])
stroke([117, 104, 154, 44, 205, 46, 184, 72], [2, 2, 7, 2])
stroke([184, 72, 168, 90, 146, 74, 170, 65], [2, 2, 4, 0])
stroke([144, 67, 167, 51, 196, 65, 224, 36], [0, 4, 3, 0])
mask = mask.transform(mask.size, Image.Transform.AFFINE, (1, .36, -104, 0, 1, 0), Image.Resampling.BICUBIC)

gold = np.linspace([254, 235, 195], [183, 142, 97], mask.height)[:, None, :]
grain = np.random.default_rng(12).normal(0, 15, (mask.height, mask.width, 1))
ink = (gold + grain).clip(0, 255) * (np.asarray(mask)[:, :, None] / 255)
signature = Image.new('RGB', canvas.size)
signature.paste(Image.fromarray(ink.astype('uint8')).resize((486, 167), Image.Resampling.LANCZOS), (556, 482))
canvas = ImageChops.lighter(canvas, signature)
canvas.save(branding / 'shanhai_splash.png', optimize=True)
