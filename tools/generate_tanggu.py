"""Bake Tanggu's painted scenery at 4x world resolution. Requires NumPy, Pillow and KaiTi.
All landscape material comes from the project's own battle painting (unpadded central crop).
Only the final PNGs and Godot maps are runtime inputs.
"""

import itertools
import json
import math
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "images/world"
SCENES = ROOT / "scenes/world"
for folder in (OUT, SCENES):
    folder.mkdir(parents=True, exist_ok=True)
MAPS = json.loads((ROOT / "content/tanggu.json").read_text("utf8"))["maps"]
PAINT = (
    Image.open(ROOT / "images/backgrounds/tanggu_painted/battlefield.png")
    .convert("RGB")
    .crop((640, 344, 2240, 1244))
)
S = 4
R = random.Random(461)
rand = R.randint
pick = R.choice
u = R.uniform
NG = np.random.default_rng(461)
ink = "#1b2228"
wood = "#573932"
gold = "#e4b875"
cream = "#fff1c9"
red = "#a13b26"
pale = "#c8ad82"


def canvas(w, h, bg=None):
    global img, d
    img = Image.new("RGBA", (w * S, h * S), bg)
    d = ImageDraw.Draw(img)


def pt(x, y):
    return round(S * x), round(S * y)


def box(x, y, w, h, c):
    a, b = pt(x, y)
    e, f = pt(x + w, y + h)
    d.rectangle((a, b, max(a, e - 1), max(b, f - 1)), fill=c)


def line(x, y, X, Y, c, w=0.62):
    d.line([pt(x, y), pt(X, Y)], fill=c, width=max(1, round(w * S)))


def stroke(points, c, w=0.65):
    d.line(
        [pt(x, y) for x, y in points], fill=c, width=max(1, round(w * S)), joint="curve"
    )


def oval(x, y, w, h, c):
    d.ellipse([pt(x - w, y - h), pt(x + w, y + h)], fill=c)


def poly(points, c):
    d.polygon([pt(x, y) for x, y in points], c)


def patch(rect, x, y, w, h):
    img.paste(PAINT.crop(rect).resize(pt(w, h), Image.Resampling.LANCZOS), pt(x, y))


def noise(w, h, step):
    return np.asarray(
        Image.fromarray(
            NG.normal(0, 1, (max(2, h // step), max(2, w // step))).astype("f")
        ).resize((w, h), Image.Resampling.BICUBIC)
    )


def save(key, texture=1.0):
    # Vary pigment deposition on three scales, and borrow mineral grain from the shore.
    w, h = img.size
    out = img
    if texture:
        pigment = (
            noise(w, h, 118) * 8
            + noise(w, h, 31) * 5
            + noise(w, h, 8) * 4
            + noise(w, h, 2) * 3
        )
        granule = ImageOps.grayscale(PAINT.crop((0, 662, 1600, 878)))
        rough = Image.new("L", (w, h))
        for j in range(0, h, granule.height):
            for i in range(0, w, granule.width):
                rough.paste(
                    ImageOps.flip(granule) if j // granule.height % 2 else granule,
                    (i, j),
                )
        p = np.asarray(rough, dtype="f")
        pigment += 0.44 * (p - np.asarray(rough.filter(ImageFilter.GaussianBlur(8))))
        pigment += NG.normal(0, 2.5, (h, w)).astype("f")
        a = np.asarray(img).copy()
        for k in range(3):
            a[:, :, k] = np.clip(a[:, :, k] + pigment * texture, 0, 255)
        out = Image.fromarray(a)
        if not key.startswith("actor"):
            # Ink edges wick on paper, but preserve the object footprint and readable strokes.
            jitter = noise(w, h, 9) * 0.87 + noise(w, h, 3) * 0.45
            yy = np.arange(h).reshape(-1, 1)
            xx = np.arange(w)
            a = a[
                np.clip(yy + jitter.round().astype("i"), 0, h - 1),
                np.clip(xx + np.roll(jitter, 4, axis=1).round().astype("i"), 0, w - 1),
            ]
            out = Image.fromarray(a).filter(ImageFilter.GaussianBlur(0.46))
    out.save(OUT / (key + ".png"), compress_level=5)


def glow(x, y, r, c=(255, 179, 75), power=128):
    n = round(r * S)
    t = np.linspace(-1, 1, n * 2)
    alpha = (np.maximum(0, 1 - (t**2 + t[:, None] ** 2) ** 0.5) ** 2 * power).astype(
        "uint8"
    )
    light = Image.new("RGBA", (n * 2, n * 2), c)
    light.putalpha(Image.fromarray(alpha))
    img.alpha_composite(light, pt(x - r, y - r))


def lamp(x, y):
    line(x, y - 17, x, y + 18, wood, 0.8)
    line(x, y + 9, x, y + 18, red, 1.7)
    box(x - 1, y + 12, 2, 1, gold)
    for i in range(6):
        line(x, y + 13, x + u(-1.8, 1.8), y + u(16, 21), "#b04929", 0.3)
    for i, c in enumerate(
        ["#521d18", "#982f1e", "#c84b23", "#e7722b", "#fd9e44", "#ffdb7a"]
    ):
        oval(x, y, 7.6 - i * 0.94, 10 - i * 1.1, c)
    for j in range(-8, 9, 2):
        line(x - 6, y + j, x + 6, y + j, "#ac4923", 0.22)
    for j in (-10, 8):
        box(x - 4.5, y + j, 9, 2.5, ink)
        box(x - 4, y + j + 0.2, 8, 0.7, gold)
    glow(x, y, 27, power=178)


def ring(x, y, r, c, w=1):
    d.ellipse(
        [pt(x - r, y - r), pt(x + r, y + r)], outline=c, width=max(1, round(w * S))
    )


def motif(x, y, r):
    oval(x, y, r, r, ink)
    ring(x, y, r - 0.6, gold, 0.7)
    ring(x, y, r - 2, pale, 0.4)
    oval(x, y, r * 0.48, r * 0.48, "#e18037")
    oval(x, y, r * 0.33, r * 0.33, cream)
    for i in range(12):
        t = i * math.pi / 6
        stroke(
            [
                (x + r * k * math.cos(t + a), y + r * k * math.sin(t + a))
                for k, a in ((0.39, 0), (0.62, 0.4), (0.74, 0.2))
            ],
            gold,
            0.5,
        )
    glow(x, y, r * 2, power=72)


def timber(x, y, w, h):
    box(x, y, w, h, "#372728")
    box(x + 0.5, y, w * 0.68, h, "#764435")
    box(x + w * 0.3, y, w * 0.3, h, "#8d5540")
    box(x + 0.4, y, 0.7, h, "#c38f61")
    for _ in range(int(w * 1.6)):
        i = u(0.4, w)
        j = u(0, h)
        line(
            x + i,
            y + j,
            x + i + 0.2,
            y + min(h, j + u(4, 26)),
            pick([wood, "#b17448", "#644439"]),
            0.23,
        )
    for k in (0, h - 4):
        box(x, y + k, w, 3, ink)
        box(x, y + k + 0.6, w, 0.5, gold)


def fret(x, y, w, h, sky=False):
    box(x - 3, y - 3, w + 6, h + 6, ink)
    box(x - 2, y - 2, w + 4, h + 4, "#9c734f")
    box(x, y, w, h, "#f7cc87")
    if sky:
        patch((120, 145, 965, 551), x, y, w, h)
    for i in range(0, w + 1, 5):
        box(x + i, y, 0.8, h, "#45342f")
    for j in (0, 4, h - 4, h):
        box(x, y + j, w, 0.8, "#49342f")
    for i in range(0, w - 4, 5):
        for j, s in ((4, 1), (h - 4, -1)):
            stroke(
                [(x + i, y + j), (x + i + 2.5, y + j + s * 3.5), (x + i + 5, y + j)],
                wood,
                0.6,
            )
    box(x - 3, y + h + 1, w + 7, 2, wood)
    box(x - 3, y + h + 1, w + 7, 0.5, gold)


def roof(cx, base, w, h):
    # Curved sweep, corded ridge, glazed tile ribs and individual round endcaps.
    def roof_pt(t, f):
        return cx + w * t * (0.64 + 0.36 * f**1.6), base - h + h * (f**0.77) - (
            h * 0.18 + f * 6
        ) * abs(t) ** 5 + f * 2 * math.sin(2 * t)

    def row(f):
        return [roof_pt(i / 60, f) for i in range(-60, 61)]

    poly(row(0) + row(1)[::-1], "#3b4444")
    stroke(row(1), ink, 9)
    for k in range(1, 13):
        a = row((k - 1) / 12)
        b = row(k / 12)
        poly(a + b[::-1], pick(["#485254", "#374247", "#41494c", "#333e43"]))
        stroke(b, "#242729", 0.7)
    n = max(8, int(w / 4.2))
    for m in range(-n, n + 1):
        t = m / n
        pts = [roof_pt(t, j / 28) for j in range(29)]
        stroke(pts, "#202831", 2.45)
        stroke([(x - 0.5, y) for x, y in pts], "#818887", 1.05)
        stroke([(x - 0.8, y) for x, y in pts], "#c0b398", 0.31)
        for k in range(1, 12):
            x, y = roof_pt(t, k / 12)
            line(x - 1.1, y, x + 0.65, y + 0.3, "#2d373a", 0.48)
        x, y = pts[-1]
        oval(x, y, 1.6, 1.75, ink)
        ring(x, y, 1.45, "#9f8662", 0.45)
        if m % 2 == 0:
            oval(x, y, 0.5, 0.5, gold)
    for f in (0, 1):
        path = [(x, y + (-1 if f == 0 else 3)) for x, y in row(f)]
        stroke(path, ink, 3.9)
        stroke(path, "#856948", 1.3)
        stroke([(x, y - 0.7) for x, y in path], gold, 0.52)
        for sign in (-1, 1):
            x, y = path[0 if sign < 0 else -1]
            curve = [(x + sign * i, y - 0.8 * i - i * i * 0.075) for i in range(10)]
            stroke(curve, "#191e20", 3)
            stroke(curve, "#bb8744", 0.68)
            poly(
                [
                    (x - sign * 9, y),
                    (x, y - 7),
                    (x + sign * 3, y - 5),
                    (x + sign * 9, y - 17),
                    (x + sign * 6, y - 3),
                    (x, y + 1),
                ],
                "#282828",
            )
            oval(x + sign * 1, y - 4.7, 0.75, 0.75, gold)


def house(big):
    canvas(264, 187)
    x = 132
    w = 98 if big else 80
    box(x - w, 90, 2 * w, 94, "#322c2b")
    box(x - w + 4, 111, w * 2 - 8, 62, "#bfaa89")
    for i in range(16):
        box(
            x - w + 4,
            110 + i * 2,
            w * 2 - 8,
            2,
            f"#{83 + i * 7:02x}{64 + i * 6:02x}{53 + i * 5:02x}",
        )
    for y in [172, 179]:
        for i in range(x - w, x + w - 7, 12):
            box(i, y, 11, 6, pick(["#736b5c", "#868071", "#a19072"]))
            box(i, y, 11, 0.7, pale)
    for shift in [-w, -w + 8, -28, 22, w - 15, w - 6]:
        i = x + shift
        timber(i, 106, 6, 68)
        box(i - 2, 166, 10, 7, "#565754")
        box(i - 2, 166, 10, 1, pale)
    for j in (120, 152, 166):
        box(x - w, j, w * 2, 3, wood)
        box(x - w, j, w * 2, 0.7, pale)
    for s in (-1, 1):
        z = x + s * (w // 2 + 7)
        fret(z - 15, 130, 30, 19)
        for i in range(-13, 15, 7):
            timber(z + i, 154, 6, 12)
        box(z - 19, 150, 38, 2, ink)
        for j in range(12):
            sx = x + s * (26 + j * (w - 32) / 12)
            box(sx, 110, 3, 9, wood)
            box(sx - 1, 113, 5, 2, gold)
    for i in range(5):
        box(x - 21 - 2 * i, 172 + i * 3, 42 + 4 * i, 3, "#746655")
        box(x - 21 - 2 * i, 172 + i * 3, 42 + 4 * i, 1.6, "#d0b793")
    box(x - 21, 126, 42, 46, "#211f20")
    box(x - 18, 139, 36, 33, "#302927")
    for i in range(6):
        box(x - 18, 153 + 3 * i, 36, 0.45, "#674631")
    for s in (-1, 1):
        i = x + s * 17
        timber(i - 4, 126, 7, 46)
        box(i - 2, 140, 2, 4, gold)
        poly(
            [
                (x, 128),
                (x + s * 14, 128),
                (x + s * 14, 150),
                (x + s * 12, 149),
                (x + s * 6, 147),
                (x + s * 3, 141),
            ],
            "#693128",
        )
        for k in range(5):
            line(i - s * 3, 148, i - s * (3 + k * 2), 130, "#a94f33", 0.45)
    if big:
        roof(x, 70, 94, 36)
        box(71, 71, 122, 10, "#54372c")
        motif(x, 69, 8)
    roof(x, 109, w + 18, 33 if big else 53)
    box(x - 28, 110, 56, 18, ink)
    box(x - 27, 111, 54, 16, gold)
    box(x - 26, 112, 52, 14, "#282827")
    d.text(
        pt(x, 119),
        "湯谷客舍" if big else "民  居",
        font=ImageFont.truetype("C:/Windows/Fonts/simkai.ttf", S * (11 if big else 13)),
        anchor="mm",
        fill=cream,
    )
    for s in (-1, 1):
        lamp(x + s * (76 if big else 38), 132)
        if big:
            line(x + s * 95, 106, x + s * 104, 148, wood, 1)
            box(x + s * 103, 117, 7, 24, red)
            box(x + s * 104, 118, 1, 20, gold)
            glow(x + s * 45, 132, 40, power=66)
    glow(132, 161, 35, power=62)
    save("inn_house" if big else "house")
    if not big:
        for i in range(8):
            timber(112 + i * 5, 126, 5, 46)
        for j in [134, 162]:
            box(112, j, 40, 2, ink)
        for i in [128, 136]:
            ring(i, 149, 2, gold, 0.7)
        box(x - 28, 110, 56, 18, "#322927")
        motif(x, 119, 8)
        save("closed")


def leaves(x, y, r, colors):
    # Small, tapered clumps of washes rather than a regular canopy outline.
    for _ in range(int(r * 2.5)):
        a = u(0, 6.28)
        rad = u(0, r)
        i = x + math.cos(a) * rad
        j = y + math.sin(a) * rad * 0.62
        w = u(0.8, 3.7)
        c = pick(colors[:3] if j >= y else colors[1:])
        oval(i, j, w, w * u(0.3, 0.76), c)
        for _ in range(9):
            xx = i + u(-w * 1.8, w * 1.8)
            yy = j + u(-w, w)
            line(
                xx,
                yy,
                xx + u(-1.6, 1.7),
                yy - u(0.2, 1.3),
                pick([c, c, pick(colors)]),
                u(0.17, 0.97),
            )


def tree(sun):
    w, b = (236, 207) if sun else (128, 126)
    canvas(w, b + 1)
    x = w / 2

    def branch(x, y, t, n, th, depth):
        endx = x + n * math.cos(t)
        endy = y + n * math.sin(t)
        path = [
            (x, y),
            (x + (endx - x) * 0.36 + u(-th, th), y + (endy - y) * 0.36),
            (x + (endx - x) * 0.6 + u(-th, th), y + (endy - y) * 0.6),
            (endx, endy),
        ]
        for pts, col, k in [
            (path, ink, 1.13),
            (path, "#48362b", 0.78),
            ([(i - th * 0.29, j) for i, j in path], "#9f8159", 0.11),
        ]:
            stroke(pts, col, max(0.24, th * k))
        if depth:
            for q in (-1, 1):
                branch(
                    endx,
                    endy,
                    t + q * u(0.28, 0.86),
                    n * u(0.58, 0.77),
                    th * 0.61,
                    depth - 1,
                )
        else:
            leaves(
                endx,
                endy,
                u(5, 11),
                pick(
                    [
                        ("#25363a", "#424a41", "#776b4e", "#c69354"),
                        ("#303b3d", "#40554e", "#687765", "#a1a277"),
                        ("#532e25", "#90462f", "#b96435", "#d99042"),
                    ]
                ),
            )

    for j in range(8):
        line(x + u(-17, 16), b - 2, x, b - 26, wood, u(1.5, 4))
    # Slightly stagger the three trunk forks; keep the trunk rooted at the foot marker.
    for t in [-1.52, -1.87, -1.13]:
        branch(x, b - 4, t, 55 if sun else 31, 13 if sun else 7, 5)
    if sun:
        # The same sun-bearing bough that hangs over the duel.
        crop = PAINT.crop((807, 0, 1600, 487)).convert("RGBA")
        a = np.array(crop)
        Y, X = np.mgrid[: a.shape[0], : a.shape[1]]
        lum = a[:, :, 1].astype(float)
        mask = (
            np.clip((162 - lum) / 37, 0, 1)
            * np.clip((X - 2) / 70, 0, 1)
            * np.clip((485 - Y) / 95, 0, 1)
            * np.clip((Y + 25) / 66, 0, 1)
        )
        a[:, :, 3] = (mask * 255).astype("uint8")
        tr = Image.fromarray(a).resize(pt(221, 153))
        img.alpha_composite(tr, pt(1, 0))
        for x, y in [
            (27, 58),
            (78, 39),
            (126, 24),
            (161, 47),
            (202, 29),
            (108, 68),
            (169, 96),
        ]:
            for i, c in enumerate(
                ["#aa5120", "#ce7232", "#e89847", "#fad277", "#ffdfa2"]
            ):
                oval(x, y, 7 - i * 0.8, 7 - i * 0.8, c)
            glow(x, y, 26, power=173)
    save("fusang" if sun else "tree")


def ceramic(x, y, r, c):
    oval(x, y + r * 0.65, r * 1.15, r * 0.45, "#423232")
    oval(x, y, r, r * 0.83, "#253034")
    oval(x, y - 1, r * 0.88, r * 0.76, c)
    oval(x - r * 0.35, y - r * 0.42, r * 0.38, r * 0.17, cream)
    oval(x, y - r * 0.77, r * 0.55, r * 0.23, pale)
    oval(x, y - r * 0.77, r * 0.41, r * 0.14, ink)
    for i in range(9):
        line(
            x - r * 0.72 + i * r * 0.16,
            y + r * 0.22,
            x - r * 0.65 + i * r * 0.16,
            y + r * 0.41,
            "#304645",
            0.4,
        )


def objects():
    canvas(108, 98)
    for k in range(5):
        y = 86 - k * 5
        oval(54, y, 34, 10, ink)
        oval(
            54,
            y - 1,
            33,
            10,
            ["#494237", "#716b5e", "#796e59", "#99917c", "#b7aa89"][k],
        )
        for i in range(9):
            t = (i + (k % 2) * 0.5) / 9 * math.pi
            line(
                54 + 33 * math.cos(t),
                y + 8 * math.sin(t),
                54 + 33 * math.cos(t),
                y + 10 * math.sin(t),
                wood,
            )
    oval(54, 64, 26, 7, ink)
    oval(54, 66, 22, 4, "#49746c")
    for x in (24, 79):
        timber(x, 38, 5, 40)
    line(54, 44, 54, 65, pale)
    roof(54, 46, 44, 20)
    save("well")
    for kind, col in [("stall", "#964835"), ("stall2", "#386366")]:
        canvas(128, 96)
        for x in (17, 103):
            timber(x, 24, 5, 71)
        box(15, 65, 98, 25, wood)
        for x in range(15, 111, 8):
            timber(x, 69, 7, 19)
        box(12, 60, 104, 10, "#533d2e")
        box(12, 59, 104, 8, "#ac7848")
        line(12, 65, 115, 65, gold)
        for i in range(3):
            x = 32 + i * 31
            oval(x, 59, 15, 6, wood)
            oval(x, 58, 14, 5, gold)
            for _ in range(22):
                a = x + u(-11, 11)
                b = 55 + u(-4, 2)
                oval(
                    a,
                    b,
                    2.8,
                    2.8,
                    pick(
                        [
                            ["#cd6038", "#d18a44"],
                            ["#658550", "#8a9857"],
                            ["#c9aa67", pale],
                        ][i]
                    ),
                )
                oval(a - 1, b - 1, 0.8, 0.7, cream)
        for x in (7, 114):
            lamp(x, 49)
        for i in range(6):
            x = 11 + i * 18
            poly(
                [
                    (x + 4, 13),
                    (x + 19, 13),
                    (x + 18, 37),
                    (x + 16, 45 + rand(-2, 2)),
                    (x + 1, 43),
                    (x, 35),
                ],
                col,
            )
            line(x + 4, 14, x, 38, pale)
            line(x, 38, x + 18, 39, gold, 0.8)
            for j in range(12):
                line(
                    x + u(2, 17),
                    14,
                    x + u(2, 16),
                    35,
                    pick(["#71503c", "#ab8466", "#564540"]),
                    0.32,
                )
            ring(x + 9, 31, 3, gold, 0.7)
        line(8, 12, 120, 12, ink, 3)
        line(8, 11, 120, 11, gold)
        save(kind)
    canvas(40, 72)
    timber(17, 23, 6, 48)
    box(11, 65, 18, 6, ink)
    lamp(20, 29)
    roof(20, 18, 15, 5)
    save("lantern")
    canvas(80, 39)
    for y in (14, 28):
        box(0, y, 80, 5, wood)
        box(0, y, 80, 1, pale)
    for x in range(3, 80, 17):
        timber(x, 5, 6, 33)
        poly([(x, 5), (x + 3, 1), (x + 6, 5)], ink)
        for y in (13, 27):
            line(x, y, x + 6, y + 4, pale, 1)
            line(x + 6, y, x, y + 4, pale, 1)
    save("fence")
    canvas(138, 119)
    for x in (26, 103):
        timber(x, 38, 10, 80)
        box(x - 4, 106, 18, 12, ink)
    box(15, 56, 108, 6, wood)
    roof(69, 50, 57, 22)
    motif(69, 54, 11)
    lamp(42, 77)
    lamp(96, 77)
    save("gate")
    canvas(144, 102)
    box(5, 8, 134, 88, wood)
    box(8, 14, 128, 74, "#865538")
    box(12, 18, 120, 68, "#dbbd83")
    for i in range(14):
        line(15 + i * 8, 15, 15 + i * 8, 84, "#967355", 0.4)
    box(10, 48, 124, 41, "#9f422d")
    box(13, 64, 118, 23, "#c16a44")
    box(15, 68, 112, 16, "#975038")
    for i in range(12):
        ring(24 + i * 9, 76, 4, pale, 0.35)
    oval(72, 45, 34, 8, "#b69a74")
    oval(72, 44, 30, 7, cream)
    box(9, 89, 124, 9, "#44302a")
    for x, k in ((4, 1), (140, -1)):
        timber(x - 3, 7, 7, 94)
        for t in range(15):
            pts = [
                (
                    x
                    + k
                    * (
                        (60 - t * 3.1) * (1 - j / 10) ** 3
                        + 5
                        + t * 0.28
                        + max(0, j - 7) ** 2 * 1.5
                    ),
                    j * 8 + 8,
                )
                for j in range(11)
            ]
            stroke(pts, pick(["#64292a", "#843c31", "#b35d3c"]), 3)
        line(x, 60, x + k * 15, 56, gold, 2)
        line(x + k * 15, 56, x + k * 14, 75, gold, 0.8)
    box(0, 5, 144, 6, wood)
    box(0, 4, 144, 1, gold)
    motif(72, 11, 10)
    save("bed")
    canvas(108, 85)
    box(2, 4, 104, 79, ink)
    box(5, 7, 98, 72, "#463128")
    for x in [3, 50, 100]:
        timber(x, 4, 5, 79)
    for y in [27, 51, 75]:
        box(4, y, 100, 3, "#945637")
        box(4, y, 100, 0.6, pale)
        for x in range(10, 94, 15):
            if rand(0, 1):
                ceramic(x + 4, y - 6, 6, pick([pale, "#77968b"]))
            else:
                for k in range(rand(2, 5)):
                    box(x - 1, y - 3 - k * 3, 13, 2.5, pick([cream, "#8eac94", gold]))
                    box(x + 2, y - 3 - k * 3, 1, 2, wood)
    save("shelf")
    canvas(126, 71)
    for x in (15, 104):
        timber(x, 28, 7, 42)
    box(7, 11, 113, 43, ink)
    box(8, 10, 111, 39, "#96613d")
    box(12, 13, 102, 32, "#634535")
    for _ in range(170):
        x = u(12, 90)
        y = u(14, 43)
        line(x, y, x + u(1, 24), y + 0.2, pick([wood, "#79513c", "#835937"]), 0.25)
    line(10, 47, 117, 47, gold)
    oval(77, 26, 16, 9, cream)
    oval(77, 26, 13, 7, "#528076")
    oval(77, 25, 10, 6, cream)
    for x in [70, 77, 82]:
        oval(x, 24 + rand(-4, 4), 4, 4, red)
        oval(x - 1, 22, 1, 1, gold)
    ceramic(38, 23, 10, "#669281")
    line(32, 20, 22, 14, pale, 2)
    for i in [23, 44]:
        oval(i, 36, 6, 4, cream)
        oval(i, 35, 4, 2, wood)
    save("table")
    canvas(110, 68)
    for i in range(3):
        x = 2 + i * 35
        timber(x, 3, 35, 64)
        box(x + 3, 6, 29, 52, pale)
        patch((i * 366, 0, i * 366 + 366, 589), x + 4, 9, 27, 46)
    save("screen")
    canvas(54, 70)
    ceramic(28, 55, 15, "#40666a")
    for i in range(18):
        x = u(4, 49)
        y = u(10, 41)
        line(27, 45, x, y, "#243f3b", 0.7)
        for j in [-1, 1]:
            poly(
                [(x, y), (x + j * 5, y + 2), (x + j * 6, y - 6), (x + j * 4, y)],
                pick(["#335346", "#61715c", "#908449"]),
            )
    save("plant")
    canvas(40, 76)
    timber(16, 21, 7, 49)
    box(9, 66, 22, 6, ink)
    lamp(20, 22)
    save("lamp")


def grade(factor, warmth):
    a = np.asarray(img).copy()
    for i, shift in enumerate([1, 0.57, 0.19]):
        a[:, :, i] = np.clip(a[:, :, i] * factor + warmth * shift, 0, 255)
    img.paste(Image.fromarray(a))


def shop_fronts():
    """Paint the three local trades onto the same timber-frame vernacular."""
    for key, title, colour in [
        ("herbs", "药 庐", "#315747"),
        ("weave", "织 坊", "#8d3434"),
        ("fisher", "渔 舍", "#2a495c"),
    ]:
        canvas(264, 187)
        with Image.open(OUT / "house.png") as house_art:
            img.alpha_composite(house_art)
        box(103, 110, 58, 18, ink)
        box(104, 111, 56, 16, gold)
        box(105, 112, 54, 14, colour)
        d.text(
            pt(132, 119),
            title,
            font=ImageFont.truetype("C:/Windows/Fonts/simkai.ttf", S * 13),
            anchor="mm",
            fill=cream,
        )
        for side in (-1, 1):
            x = 132 + side * 74
            line(x - 6, 110, x + 6, 110, pale, 1.6)
            poly(
                [(x - 6, 110), (x + 6, 110), (x + 6, 155), (x, 152), (x - 6, 155)],
                colour,
            )
            box(x - 5, 112, 0.6, 38, gold)
            box(x + 5, 112, 0.6, 38, gold)
            d.text(
                pt(x, 130),
                "\n".join(title.split()),
                spacing=3,
                font=ImageFont.truetype("C:/Windows/Fonts/simkai.ttf", S * 9),
                anchor="mm",
                align="center",
                fill=cream,
            )
            if key == "herbs":
                ceramic(x, 175, 8, "#53655c")
                leaves(x, 164, 9, ("#334134", "#566946", "#89964e", "#d99654"))
            elif key == "weave":
                for i in range(4):
                    xx = x - side * (9 + i * 7)
                    box(
                        xx - 2,
                        151,
                        6,
                        27,
                        ["#8c2e2a", "#ad5738", "#3c7164", "#6c4752"][i],
                    )
                    box(xx - 2, 175, 6, 0.9, gold)
            else:
                for i in range(3):
                    xx = x - side * (9 + i * 7)
                    line(xx, 149, xx, 169, wood)
                    oval(xx, 161, 2.3, 7, "#577071")
                    oval(xx - 1, 160, 0.75, 6, "#d2c6a4")
                    poly([(xx, 167), (xx - 3, 171), (xx + 3, 171)], ink)
        save(key + "_house", 0.25)


def board(x, y, w, h):
    for k, c in enumerate([ink, "#ab7450", wood, "#78452c"]):
        box(x + k, y + k, w - 2 * k, h - 2 * k, c)
    for _ in range(45):
        xx = u(x + 2, x + w - 12)
        yy = u(y + 2, y + h - 2)
        line(xx, yy, xx + u(1, 10), yy + 0.3, pick(["#674334", "#9a643d"]), 0.25)


def craft_props():
    canvas(46, 62)
    oval(23, 54, 17, 6, ink)
    poly([(9, 55), (8, 16), (13, 9), (30, 6), (37, 13), (35, 54)], "#484c48")
    line(10, 14, 14, 10, pale)
    line(14, 10, 30, 7, pale)
    d.text(
        pt(22, 31),
        "湯\n谷",
        font=ImageFont.truetype("C:/Windows/Fonts/simkai.ttf", S * 12),
        anchor="mm",
        align="center",
        fill=cream,
    )
    leaves(11, 55, 6, ("#3c482c", "#758245", "#8a833c", "#e2bb62"))
    save("waystone")
    canvas(150, 104)
    board(4, 14, 142, 86)
    for x in range(10, 138, 16):
        for j in range(6):
            y = 21 + j * 12
            box(x, y, 15, 11, ink)
            box(x + 1, y + 1, 13, 9, pick(["#915735", "#684431", "#7b4528"]))
            box(x + 5, y + 2, 5, 3, pale)
            oval(x + 7.5, y + 7, 1.2, 1, gold)
    for i in range(6):
        ceramic(35 + 15 * i, 9, 6, pick([pale, "#7c8c7c", "#764938"]))
    save("apothecary")
    canvas(120, 74)
    for x in [11, 99]:
        timber(x, 42, 7, 32)
    board(4, 32, 112, 27)
    ceramic(30, 29, 11, "#849284")
    ceramic(98, 35, 8, "#737e64")
    oval(63, 43, 18, 8, ink)
    oval(63, 36, 19, 11, "#635c53")
    oval(63, 33, 20, 7, pale)
    oval(63, 33, 16, 5, "#4f513d")
    line(64, 33, 86, 7, wood, 6)
    line(62, 33, 84, 7, "#be9366", 2)
    save("mortar")
    canvas(130, 86)
    for i, col in enumerate(["#bb8e43", "#75894b", "#b55b3b"]):
        x = 27 + i * 38
        timber(x - 3, 44, 7, 37)
        oval(x, 39, 24, 16, wood)
        oval(x, 36, 24, 16, gold)
        oval(x, 36, 22, 14, "#8a5831")
        for _ in range(120):
            t = u(0, math.tau)
            r = u(1, 18)
            xx = x + r * math.cos(t)
            yy = 36 + r * 0.56 * math.sin(t)
            line(xx, yy, xx + u(-2, 4), yy - u(1, 4), pick([col, col, pale, wood]), 0.9)
    save("drying")
    canvas(160, 109)
    for i in (15, 133):
        timber(i, 9, 10, 96)
    for y in [12, 72]:
        board(8, y, 142, 9)
    for i, col in enumerate(["#30504d", "#d69753", "#813133", "#354452", "#7a5a64"]):
        x = 23 + i * 22
        h = rand(62, 89)
        box(x, 12, 22, h, col)
        for k in range(6):
            line(x + 3 * k, 14, x + 3 * k + 2, 11 + h, "#543d38", 0.3)
        for j in (0, 5):
            line(x, h + 3 - j, x + 21, h + 3 - j, pale, 0.7)
        for j in range(5):
            ring(x + 3 + 4 * j, h + 0.5, 2, gold, 0.36)
        motif(x + 11, 38, 8)
    save("silks")
    canvas(154, 118)
    for x in [12, 130]:
        timber(x, 13, 10, 99)
    for y in (17, 66, 92):
        board(5, y, 143, 9)
    for i in range(60):
        x = 32 + i * 1.5
        stroke([(x, 26), (x, 62), (x - 5, 85)], pick([cream, pale, "#8e482e"]), 0.35)
    for y in (38, 55, 73):
        line(25, y, 132, y, "#4e352b", 3)
        line(24, y - 1, 133, y - 1, gold, 0.6)
    poly([(32, 83), (116, 83), (115, 113), (89, 111), (61, 116), (33, 112)], "#2f6962")
    for i in range(7):
        ring(39 + i * 12, 98, 5, pale, 0.8)
    line(35, 109, 112, 109, gold)
    save("loom")
    canvas(98, 102)
    for i in [-1, 1]:
        line(48, 54, 48 + i * 31, 97, wood, 6)
    for i in range(16):
        t = i * math.pi / 8
        line(48, 48, 48 + 38 * math.cos(t), 48 + 38 * math.sin(t), wood, 1.7)
    ring(48, 48, 38, ink, 5)
    ring(48, 48, 37, gold, 1)
    ring(48, 48, 34, wood, 2)
    motif(48, 48, 8)
    board(8, 93, 82, 7)
    save("wheel")
    canvas(160, 110)
    for x in (8, 144):
        timber(x, 10, 8, 100)
    board(5, 12, 149, 7)
    for side in (-1, 1):
        for x in range(-50, 180, 6):
            path = []
            for i in range(36):
                xx = x + side * i * 1.7
                if 17 <= xx <= 142:
                    path.append(
                        (
                            xx,
                            19
                            + i * (1.32 + 0.87 * math.sin((xx - 17) * math.pi / 125)),
                        )
                    )
            if len(path) > 1:
                stroke(path, ink, 0.92)
                stroke(path, pale, 0.35)
    for x in range(19, 142, 10):
        oval(x, 20, 2.8, 3.2, "#bf7843")
    save("net")
    canvas(121, 76)
    for i in range(3):
        x = 27 + i * 33
        y = 20 + (i % 2) * 12
        oval(x, y + 17, 19, 24, ink)
        oval(x, y + 17, 18, 23, "#a3723e")
        for k in range(-4, 5):
            stroke(
                [(x + k * 2.3, y), (x + k * 4.1, y + 17), (x + k * 2.6, y + 35)],
                wood,
                0.9,
            )
        for j in range(8, 36, 4):
            line(x - 14, y + j, x + 14, y + j, gold, 0.6)
        oval(x, y, 14, 7, gold)
        oval(x, y, 12, 5, wood)
        oval(x, y, 10, 4, ink)
    save("baskets")


def village():
    width, height = MAPS["village"]["size"]
    canvas(width, height, "#76785c")
    w, h = img.size
    Y, X = np.ogrid[:h, :w]
    y = Y.astype("f") / S
    x = X.astype("f") / S
    # The river, mist and cliffs are continuous fragments of the duel's landscape.
    delta = noise(w, h, 235) * 11 + noise(w, h, 65) * 3 + noise(w, h, 9) * 1.2
    paths = [
        [(82, 350), (848, 350)],
        [(352, 250), (352, 520), (594, 520), (594, 758)],
        [(672, 250), (672, 356)],
        [(496, 212), (496, 540)],
        [(104, 605), (108, 531), (224, 476), (499, 453)],
        [(236, 427), (236, 350)],
        [(700, 465), (700, 350)],
        [(175, 224), (175, 352)],
        [(236, 477), (251, 573), (280, 750), (774, 750)],
        [(376, 702), (376, 753)],
        [(705, 702), (705, 753)],
        [(766, 354), (781, 726), (763, 752)],
    ]
    mask = Image.new("L", (w, h))
    pen = ImageDraw.Draw(mask)
    for path in paths:
        pen.line([pt(*p) for p in path], fill=251, width=56 * S, joint="curve")
    pen.ellipse([pt(340, 317), pt(647, 501)], fill=251)
    opacity = np.clip(
        (
            np.asarray(mask.filter(ImageFilter.GaussianBlur(7 * S)), dtype="f")
            + delta * 2.7
        )
        / 255,
        0,
        1,
    )
    rgb = np.zeros((h, w, 3), dtype="uint8")
    for i, (a, b) in enumerate(zip([106, 113, 87], [184, 160, 122])):
        rgb[:, :, i] = np.clip(a + (b - a) * opacity + delta, 0, 255)
    img.paste(Image.fromarray(rgb))
    for _ in range(21800):
        X = rand(0, w - 1)
        Y = rand(0, h - 1)
        i = X / S
        j = Y / S
        if opacity[Y, X] < u(0.16, 0.93):
            for k in range(3):
                line(
                    i,
                    j,
                    i + u(-2, 2),
                    j - u(0.4, 3.6),
                    pick(["#9d955b", "#657452", "#545e4e", "#b4a36b", "#6c6b49"]),
                    u(0.15, 0.65),
                )
        elif _ % 3 == 0:
            line(
                i,
                j,
                i + u(0.8, 3),
                j + 0.5,
                pick(["#9e815b", "#ceaf81", "#c8ba97", "#987d62"]),
                0.36,
            )
    for path in paths[:4] + [[(271, 750), (775, 750)]]:
        for (x1, y1), (x2, y2) in itertools.pairwise(path):
            for k in range(0, abs(x2 - x1) + abs(y2 - y1), 19):
                for j in [-1, 0, 1]:
                    i = x1 + (k if x2 > x1 else j * 11) + u(-1, 1)
                    v = y1 + (k if y2 > y1 else j * 11) + u(-2, 2)
                    a, b = (18, 10) if x2 > x1 else (10, 18)
                    if rand(0, 6) == 0:
                        continue
                    c = pick(["#a3967e", "#b9aa91", "#b7a084", "#a2937c", "#c6b49a"])
                    p = [
                        (i + u(0, 2), v + u(0, 2)),
                        (i + a - 1, v),
                        (i + a, v + b - 2),
                        (i + a - 3, v + b),
                        (i, v + b - 1),
                    ]
                    poly(p, c)
                    stroke(p[:2], "#ddc79c", 0.45)
                    stroke(p[2:], "#796f5b", 0.6)
                    if rand(0, 2) == 0:
                        stroke(
                            [
                                (i + a / 3, v + b),
                                (i + a / 2, v + b / 2),
                                (i + a * 0.8, v + b / 2),
                            ],
                            "#827567",
                            0.37,
                        )
    # Water with shards of reflected sunlight and river stones.
    # Reflect adjacent bands so their seams do not cut across the river.
    water = PAINT.crop((519, 540, 1082, 653)).resize(pt(165, 102))
    for j in range(0, height, 102):
        img.paste(ImageOps.flip(water) if j // 102 % 2 else water, pt(798, j))
    for j in range(h):
        v = j / S
        i = 818 + math.sin(v / 39) * 5 + math.sin(v / 6) * 1.3 + u(-2, 2)
        line(798, v, i, v, "#94855d", 0.32)
        line(i, v, i + u(6, 10), v, "#6a604e", 0.3)
        line(i + 10, v, i + 13, v, "#d6c8a5", 0.3)
    for i in range(1050):
        v = u(0, height)
        xx = u(809, 831) + math.sin(v / 39) * 5
        r = u(0.7, 7)
        oval(xx, v, r, r * 0.59, pick(["#4c524d", "#6d6c55", "#595954"]))
        line(xx - r * 0.65, v - r * 0.4, xx + r * 0.5, v - r * 0.52, pale, 0.38)
        if i % 3 == 0:
            line(
                xx, v, xx + u(-4, 4), v - r * 2, pick([wood, "#405344", "#937944"]), 0.6
            )
    for i in range(1800):
        xx = u(836, 960)
        v = u(0, height)
        line(xx, v, xx + u(1, 9), v, pick([cream, "#c2c8ab", "#92ac9b"]), 0.32)
    # Moored skiff, reflected hull, oar and mooring rope at the village landing.
    for ix, iy in [(855, 395), (922, 250)]:
        for k in range(18):
            t = u(0, 6.283)
            r = u(8, 31)
            line(
                ix + math.cos(t) * r,
                iy + math.sin(t) * r * 0.38,
                ix + math.cos(t) * r + u(1, 9),
                iy + math.sin(t) * r * 0.38,
                pale,
                0.55,
            )
    line(810, 368, 855, 346, wood, 1.2)
    poly(
        [(844, 301), (867, 323), (883, 391), (877, 412), (858, 389), (844, 327)],
        "#3b5d57",
    )
    hull = [
        (843, 300),
        (859, 318),
        (876, 387),
        (875, 413),
        (854, 391),
        (840, 323),
        (843, 300),
    ]
    poly(hull, "#5c4533")
    stroke(hull, ink, 2)
    stroke(hull, pale, 0.7)
    for i in range(10):
        v = 317 + i * 8
        xx = 842 + 1.95 * i
        line(xx, v, xx + 14, v - 3, "#967251", 6)
        line(xx, v, xx + 14, v - 3, "#493831", 0.7)
    for i in range(5):
        line(848 + 2 * i, 349 + 5 * i, 870 + 2 * i, 345 + 5 * i, "#45352d", 5)
        line(848 + 2 * i, 347 + 5 * i, 870 + 2 * i, 343 + 5 * i, "#be9a60", 2)
    line(834, 392, 883, 363, wood, 2)
    line(834, 391, 883, 362, pale, 0.6)
    for left, top in [(84, 241), (132, 466), (531, 551)]:
        for i in range(6):
            v = top + 8 * i
            line(left, v, left + 75, v, "#674f3d", 7)
            line(left, v - 2, left + 75, v - 2, "#bd8a50", 1)
            for j in range(21):
                xx = left + u(1, 73)
                line(xx, v, xx - 3, v - 7, "#344737", 1)
                line(xx, v, xx + 3, v - u(7, 13), "#af994d", 1.25)
    # Join the same mountain valley at the distant edge, blending out under the pines.
    sky = PAINT.crop((0, 0, 1600, 565)).resize(pt(960, 177))
    a = np.linspace(0, 1, 177 * S)[:, None]
    alpha = np.clip((1 - a) * 2.5 + 0.008 * delta[: 177 * S, :], 0, 1)
    img.paste(sky, (0, 0), Image.fromarray((255 * alpha).astype("uint8")))
    cols = ("#2a3835", "#485749", "#666d4d", "#a59a61")
    autumn = ("#582d28", "#803e2a", "#a35b2e", "#cda151")
    for i in range(250):
        xx = u(0, 804)
        v = pick([u(height - 60, height + 2), u(82, 139)])
        if i % 4 == 0:
            xx = u(0, 52)
            v = u(0, height)
        leaves(xx, v, u(9, 28), pick([cols, cols, autumn]))
    for j in range(4200):
        i = R.gauss(496, 65)
        v = R.gauss(250, 65)
        line(
            i,
            v,
            i + u(-2, 2),
            v + u(-1, 1),
            pick(["#883f27", "#ab5732", "#9f632c", "#e6aa52", "#ffd187"]),
            u(0.15, 0.85),
        )
    for kind, xx, v, r, _ in MAPS["village"]["props"]:
        if kind.endswith("house") or kind in ("tree", "fence"):
            for side in [-1, 1]:
                leaves(xx + side * (r + 3), v, u(6, 14), pick([autumn, cols]))
    grade(
        0.96 + noise(w, h, 233) * 0.068,
        22 * np.exp(-(((x - 501) / 202) ** 2) - ((y - 210) / 109) ** 2),
    )
    save("village", 1.28)


def room(key):
    canvas(640, 360, ink)
    w, h = img.size
    patch((0, 0, 1600, 830), 0, 0, 640, 360)
    img.alpha_composite(Image.new("RGBA", img.size, (16, 25, 32, 197)))
    box(45, 20, 550, 319, "#271e20")
    box(52, 25, 536, 302, "#65402d")
    box(60, 41, 520, 281, "#49302b")
    for j in range(99, 320, 11):
        for i in range(67, 565, 56):
            x = i - (j // 11 % 2) * 25
            c = pick(["#906348", "#886146", "#81533d", "#906442", "#785239"])
            box(x, j, 55.5, 10.4, c)
            for _ in range(42):
                dx = u(0, 36)
                dy = u(0.3, 9)
                line(
                    x + dx,
                    j + dy,
                    x + dx + u(2, 20),
                    j + dy + 0.25,
                    pick(["#a1714b", "#674131", "#855a3c"]),
                    0.25,
                )
            line(x, j, x + 56, j, "#513831", 0.63)
            line(x + 2, j + 1, x + 54, j + 1, "#b0865b", 0.38)
    for x in [49, 565]:
        box(x, 32, 26, 275, "#30252a")
        timber(x + 6, 36, 14, 272)
        for j in range(47, 306, 47):
            box(x - 4, j, 32, 7, "#292328")
            box(x - 3, j, 30, 1, gold)
    # Central mountain scroll, latticed bays overlooking the actual valley.
    patch((39, 46, 1490, 619), 71, 30, 495, 72)
    for i in range(6):
        x = 76 + i * 82
        box(x, 30, 78, 4, wood)
        box(x, 95, 78, 4, wood)
        for k in range(11):
            xx = x + k * 7
            line(xx, 35, xx, 97, wood, 0.8)
            for j in (42, 89):
                stroke(
                    [
                        (xx, j),
                        (xx + 3.5, j - 5),
                        (xx + 7, j),
                        (xx + 3.5, j + 5),
                        (xx, j),
                    ],
                    wood,
                    0.77,
                )
        for j in (42, 89):
            line(x, j, x + 75, j, wood, 0.9)
        timber(x - 3, 28, 7, 77)
    for j in (26, 99):
        box(58, j, 525, 6, ink)
        box(58, j + 1, 525, 2, "#935c3b")
        box(58, j + 1, 525, 0.45, gold)
    for i in range(13):
        x = 67 + 40 * i
        poly([(x - 7, 30), (x + 7, 30), (x + 4, 38), (x, 42), (x - 5, 38)], wood)
        line(x - 6, 33, x + 6, 33, gold)
    box(290, 26, 60, 80, "#422a26")
    box(296, 31, 48, 68, gold)
    patch((723, 15, 1541, 632), 298, 33, 44, 64)
    motif(320, 29, 9)
    for x in (88, 227, 418, 552):
        lamp(x, 61)
    for x in (45, 350):
        box(x, 292, 245, 46, ink)
        for j in range(8):
            box(x, 294 + j * 5, 245, 4, "#454b4d")
            line(x, 294 + j * 5, x + 245, 294 + j * 5, "#767166")
        for i in range(0, 245, 6):
            line(x + i, 294, x + i, 334, ink, 2.4)
            line(x + i, 294, x + i, 334, "#96917c", 0.4)
        box(x, 331, 245, 3, wood)
        box(x, 332, 245, 0.7, pale)
    for j in range(4):
        box(290 - 3 * j, 299 + 9 * j, 60 + 6 * j, 9, ink)
        box(290 - 3 * j, 299 + 9 * j, 60 + 6 * j, 7, "#a48b68")
        box(290 - 3 * j, 300 + 9 * j, 60 + 6 * j, 0.8, "#f8d598")
    # Woven floor cloth and brocade border, with a bronze solar medallion.
    rug = {
        "inn": "#315358",
        "home": "#733a2e",
        "herbs": "#455748",
        "weave": "#553349",
        "fisher": "#33485b",
    }[key]
    for x, y, ww, hh in [
        (269, 122, 103, 165),
        (363 if key == "inn" else 186, 174, 123, 86),
    ]:
        for k, c in enumerate([ink, pale, wood, gold, rug, pale, rug]):
            box(x + k, y + k, ww - 2 * k, hh - 2 * k, c)
        for j in range(4, hh - 5, 7):
            for i in (x + 9, x + ww - 9):
                stroke(
                    [
                        (i, y + j),
                        (i + 2.8, y + j + 3.5),
                        (i, y + j + 7),
                        (i - 2.8, y + j + 3.5),
                        (i, y + j),
                    ],
                    pale,
                    0.45,
                )
        for i in range(2, ww, 2):
            line(x + i, y + hh, x + i, y + hh + u(0.5, 4), pale, 0.4)
    for r, c in [(37, pale), (34, gold), (31, pale), (19, gold)]:
        ring(320, 206, r, c, 0.58)
    for i in range(16):
        t = i * math.pi / 8
        stroke(
            [
                (320 + r * math.cos(t + a), 206 + r * math.sin(t + a))
                for r, a in [(16, 0), (24, 0.14), (31, 0), (24, -0.14), (16, 0)]
            ],
            pale,
            0.52,
        )
    motif(320, 206, 14)
    for x in [84, 169, 252, 342, 412, 498]:
        ray = Image.new("RGBA", img.size)
        p = ImageDraw.Draw(ray)
        for i in range(8):
            xx = x + i * 7
            p.polygon(
                [pt(xx, 102), pt(xx + 5, 102), pt(xx - 50, 237), pt(xx - 55, 237)],
                (255, 218, 142, 45),
            )
        for j in range(3):
            p.line(
                [pt(x - j * 24, 110 + 52 * j), pt(x + 50 - j * 24, 110 + 52 * j)],
                fill=(255, 238, 170, 0),
                width=7,
            )
        img.alpha_composite(ray.filter(ImageFilter.GaussianBlur(3)))
    Y, X = np.ogrid[:h, :w]
    Y = Y.astype("f") / S
    X = X.astype("f") / S
    grade(
        np.clip(1.16 - ((X - 315) / 460) ** 2 - ((Y - 146) / 299) ** 2, 0.39, 1.08),
        13 * np.exp(-(((Y - 79) / 72) ** 2)),
    )
    glow(331, 319, 52, power=123)
    glow(297, 111, 157, power=69)
    save(key, 0.93)


def profile(idx, x, b, head, side, walk, robe, hair, raised=False):
    """Draw one side view in local coordinates, including gait and far arm."""
    mid, hi, shade = robe

    def pt2(a, h):
        return x + side * a, head + h

    def shape(points, c):
        poly([pt2(*p) for p in points], c)

    def brush(points, c, w=0.55):
        stroke([pt2(*p) for p in points], c, w)

    def spot(a, h, w, r, c):
        oval(*pt2(a, h), w, r, c)

    foot = b - head
    young = idx in (1, 3, 5)
    elder = idx in (2, 6)
    for depth in [-1, 1]:
        shift = depth * (walk * 5.9 if walk else 2.45)
        lift = 1.25 if walk * depth < 0 else 0
        yy = foot - 1 - lift - (0.9 if depth < 0 else 0)
        brush([(depth * 2, foot - 12), (shift, yy - 2)], ink, 3.6)
        spot(shift + 1, yy, 2.85, 1.38, ink)
        brush([(shift - 1, yy + 1), (shift + 3.4, yy + 1)], wood, 0.52)
        brush([(shift - 1, yy - 3), (shift + 1, yy - 3)], pale, 0.7)
    # A narrow shoulder and an oblique collar, not a front-facing torso with a single eye.
    arm = 6 + 3.5 * walk
    brush([(2, 9), (arm, 18)], shade, 5)
    spot(arm + 1, 19, 1.4, 2, "#dc9b72")
    shape(
        [
            (-5, 7),
            (2, 6),
            (5, 9),
            (4, 17),
            (7, foot - 5),
            (2, foot - 3),
            (-10, foot - 5),
            (-5, 16),
        ],
        ink,
    )
    shape(
        [
            (-4, 8),
            (4, 10),
            (3, 16),
            (6, foot - 6),
            (0, foot - 4),
            (-8, foot - 6),
            (-4, 16),
        ],
        mid,
    )
    shape([(-4, 12), (0, 16), (-4, foot - 5), (-8, foot - 6), (-4, 15)], shade)
    brush([(2, 7), (4, 10), (1, 15)], cream, 1.1)
    brush([(3, 17), (5, foot - 6)], hi, 0.72)
    brush([(-9, foot - 6), (1, foot - 4), (6, foot - 6)], gold, 0.7)
    brush([(-5, 16), (4, 16)], wood, 2.5)
    spot(4, 16, 1.3, 1.3, gold)
    if not raised:
        shift = -walk * 4
        shape([(-4, 8), (0, 9), (shift + 3, 19), (shift - 4, 22), (-6, 13)], shade)
        brush([(-3, 9), (-3, 13), (shift - 1, 19)], mid, 4.8)
        brush([(-5, 9), (-5, 13), (shift - 3, 20)], hi, 0.74)
        brush([(shift - 4, 20), (shift + 2, 18)], gold, 0.84)
        spot(shift + 1, 20, 1.25, 1.6, "#ebb283")
    if idx == 0:
        shape(
            [
                (-4, 6),
                (-11, 9 + walk),
                (-18, 8 + walk),
                (-13, 12),
                (-16, 15),
                (-8, 12),
                (-4, 8),
            ],
            red,
        )
        brush([(-4, 7), (-10, 10 + walk), (-16, 10 + walk)], "#e87b46", 0.9)
        brush([(-5, 7), (1, 8), (5, 6)], "#c5442a", 2.3)
    # Distinct forehead, nose, lower lip and jaw. The silhouette is mirrored at source.
    spot(-0.8, -1, 6.8, 7.4, hair)
    face = [
        (-2.3, -3.1),
        (3.6, -5.3),
        (5.8, -3.2),
        (6.25, -0.5),
        (6, 0.8),
        (6.65 if young else 7.35, 2.24),
        (6, 2.85),
        (5.65, 4.9),
        (4.15, 6.15 if young else 6.5),
        (1.8, 6.2),
        (-1, 4.5),
        (-3.3, 2.3),
    ]
    shape(face, "#edb982")
    brush(face[2:11], "#52342d", 0.54)
    shape(
        [
            (0, -2),
            (4.3, -4),
            (5.5, -2.3),
            (5.9, 0.4),
            (5.25, 2.2),
            (3.8, 4.2),
            (0.3, 3.3),
        ],
        "#ffdbab",
    )
    brush([(2.3, -0.55), (3.45, -0.9), (5.05, -0.65)], hair, 0.7 if elder else 0.43)
    brush([(2.55, 0.5), (3.8, 0.6), (5.0, 0.91)], ink, 0.56)
    spot(4.06, 1.32, 0.65, 0.64 if elder else 0.86, "#342326")
    spot(4.28, 1.12, 0.2, 0.19, cream)
    if elder:
        brush([(2.15, 1.88), (3.4, 2.28)], "#b57856", 0.36)
    brush(
        [(3.94, 3.82 if young else 4.18), (4.65, 4.22), (5.57, 4.06)], "#9a4436", 0.47
    )
    spot(2.5, 2.85, 0.94, 0.35, "#e8997c")
    # Swept fringe, temple, ear and gathered nape.
    shape(
        [
            (-6, -4),
            (-4, -7),
            (1, -8.5),
            (5, -6.8),
            (7, -2),
            (4, -3.1),
            (3.7, -1.45),
            (1, -3.3),
            (0.6, 0.7),
            (-0.7, 3),
            (-1, 5),
            (-3, 6),
            (-6, 2),
        ],
        hair,
    )
    spot(-1.34, 1.9, 1.12, 1.45, "#d68e65")
    spot(-1.2, 1.7, 0.91, 1.15, "#f5c894")
    brush([(-2, 2.1), (-1.6, 1.25), (-0.8, 1.5)], "#b26d52", 0.33)
    brush([(0.45, -2), (0.4, 2), (-0.7, 4.4)], hair, 0.88)
    shape([(-7, 0), (-4, 1), (-3, 7), (-7, 11), (-5, 7)], hair)
    if idx in (1, 3):
        shape([(-6, -2), (-2.45, 1), (-2.15, 8), (-5, 14), (-4.5, 8), (-8, 12)], hair)
        brush([(-1.25, 3), (-1.25, 4.75)], gold, 0.52)
        spot(-1.25, 4.8, 0.58, 0.79, "#89cfbc")
    for h in [-3.5, -2.2]:
        brush([(-6, h + 1), (-4, h - 1), (0, h - 3), (3, h - 2)], "#62505a", 0.42)
    if elder:
        shape([(1, 5), (4.6, 6), (5.5, 4.5), (5.2, 8.7), (2, 7.5)], hair)
    if idx in (2, 4, 6):
        shape([(-11, -2), (-2, -11), (10, -4), (5, -2), (-5, -1)], ink)
        shape([(-10, -3), (-2, -10), (9, -4), (-3, -2)], "#976843")
        for i in range(-8, 9, 2):
            brush([(-2, -10), (i, -3.8)], gold, 0.45)
        brush([(-10, -2), (-3, -2), (9, -4)], pale, 0.71)
    else:
        spot(-3, -9, 3.43, 3.45, ink)
        spot(-3, -9.6, 2.35, 1.85, "#403640")
        brush([(-6, -6.9), (-1, -8.3)], red if idx == 0 else gold, 1.32)
        brush([(-8, -7.5), (0.8, -9.2)], gold, 0.5)
        spot(-7.6, -7.5, 1.18, 1.18, "#87c6b2")
        if idx in (1, 3):
            spot(-5, -4.5, 1.9, 1.9, red)
            spot(-5, -4.5, 0.83, 0.83, gold)


def life_art():
    """Ten plot frames. Reserve the bottom centre for the actor's feet."""
    canvas(400, 46)
    for f in range(10):
        x = 20 + 40 * f
        wet = f in [3, 5, 7]
        y = 30
        shape = [
            (x - 17, y - 12),
            (x - 10, y - 14),
            (x + 16, y - 13),
            (x + 18, y + 11),
            (x + 13, y + 13),
            (x - 17, y + 12),
        ]
        poly(shape, "#664c35")
        stroke(shape + [shape[0]], "#d4ad65", 0.76)
        for r in range(4):
            v = y - 10 + r * 6
            line(x - 15, v + 1, x + 15, v + 1, "#47382f" if wet else "#95653e", 5)
            line(x - 14, v, x + 14, v, "#6a5143" if wet else "#bd8a58", 2)
            for _ in range(23):
                xx = x + u(-15, 14)
                yy = v + u(-1, 2)
                line(
                    xx,
                    yy,
                    xx + u(0.3, 1.6),
                    yy + 0.2,
                    pick(["#4c3d2f", "#967250", "#ca975e"]) if not wet else "#60706b",
                    0.4,
                )
        if f == 0:
            for _ in range(24):
                xx = x + u(-14, 14)
                yy = y + u(-10, 10)
                line(
                    xx,
                    yy,
                    xx + u(-3, 3),
                    yy - u(1, 5),
                    pick(["#a3a65c", "#676a42", "#ecb459"]),
                    0.8,
                )
        elif f >= 2:
            for dx, dy in [(-7, -4), (7, -4), (-7, 7), (7, 7)]:
                xx = x + dx
                yy = y + dy
                if f == 8:
                    for j in range(6):
                        t = j * math.pi / 3
                        oval(
                            xx + math.sin(t) * 4,
                            yy - 3 + math.cos(t) * 3,
                            3.2,
                            3.2,
                            "#375a39",
                        )
                        oval(
                            xx + math.sin(t) * 4,
                            yy - 4 + math.cos(t) * 3,
                            2.9,
                            2.9,
                            "#84b653",
                        )
                    oval(xx, yy - 6, 3, 4, "#c6db75")
                    line(xx, yy - 3, xx + 1, yy - 8, cream, 1)
                else:
                    for j in (-1, 1):
                        n = 6 if f < 6 else 12
                        poly(
                            [(xx, yy), (xx + 4 * j, yy - n), (xx + j, yy - 2)],
                            "#c1c75c" if j > 0 else "#5f983c",
                        )
                        line(xx, yy, xx + j * 4, yy - n, "#6a8b39", 0.45)
                    if f == 9:
                        line(xx, yy, xx - 2, yy - 18, gold, 0.93)
                        for i in range(5):
                            oval(
                                xx - 2 + i * 0.65,
                                yy - 18 + i * 1.75,
                                1.84,
                                1.52,
                                "#a14223",
                            )
                            oval(
                                xx - 2 + i * 0.65,
                                yy - 18 + i * 1.75,
                                1.2,
                                0.87,
                                "#f79034",
                            )
        if wet:
            poly([(x + 12, y + 4), (x + 9, y + 9), (x + 15, y + 9)], "#90e0dd")
            oval(x + 12, y + 9, 2.9, 2.6, "#90e0dd")
        if f >= 8:
            motif(x + 12, 11, 5)
    save("fields", 0.54)
    canvas(42, 34)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = 21 + sx * 19, 17 + sy * 15
            for c, r in [(ink, 2.4), ("#fff0a4", 1.24)]:
                stroke([(x - sx * 7, y), (x, y), (x, y - sy * 6)], c, r)
    save("field_focus", 0)
    canvas(96, 48)
    for i, label in enumerate(["田", "市", "钓", "宿"]):
        x = 12 + i * 24
        oval(x, 15, 9.5, 9.5, ink)
        ring(x, 15, 8.6, gold, 0.8)
        poly([(x - 3, 25), (x, 29), (x + 3, 25)], gold)
        d.text(
            pt(x, 15),
            label,
            font=ImageFont.truetype("C:/Windows/Fonts/simkai.ttf", S * 12),
            anchor="mm",
            fill=cream,
        )
    save("life_signs", 0.17)


ROBES = [
    ("#226564", "#90d5b1", "#142e39"),
    ("#ad4833", "#edb079", "#501f24"),
    ("#875f42", "#dec68d", "#35272b"),
    ("#684b54", "#d99873", "#432b38"),
    ("#4c7770", "#96beab", "#233c42"),
    ("#ad7236", "#ffd279", "#6c3a23"),
    ("#61705b", "#c2b780", "#2f403b"),
]


def actor(idx):
    # Layered ink silhouettes; facing and gait are built independently of combat assets.
    canvas(160, 224)
    mid, hi, shade = ROBES[idx]
    hair = "#202032" if idx not in (2, 6) else "#4d4843"
    skin = "#e2b589"
    for face in range(4):
        for f in range(4):
            x = f * 40 + 20
            b = face * 56 + 51
            walk = [0, 1, 0, -1][f]
            side = [0, -1, 1, 0][face]
            dy = abs(walk)
            head = b - 37 + dy + (5 if idx == 5 else 0)

            def path(points, c, w=0.55, x=x, head=head):
                stroke([(x + i, head + j) for i, j in points], c, w)

            def fill(points, c, x=x, head=head):
                poly([(x + i, head + j) for i, j in points], c)

            oval(x, b, 13, 3, "#10162355")
            oval(x, b, 8, 2, "#111c2566")
            if side:
                profile(idx, x, b, head, side, walk, (mid, hi, shade), hair)
                continue
            for i in (-1, 1):
                xx = x + i * 3
                yy = b + i * walk * 2
                line(x + i * 3, b - 14, xx, yy - 2, ink, 4.3)
                oval(xx, yy - 2, 3.3, 1.6, ink)
                line(xx - 1, yy - 5, xx + 2, yy - 5, pale, 0.45)
            # Robes have an offset hem, long sleeves and a silk sash.
            fill(
                [
                    (-5, 6),
                    (-7, 10),
                    (-5, 18),
                    (-10 - walk, b - head - 5),
                    (-3, b - head - 3),
                    (8, b - head - 5),
                    (5, 16),
                    (6, 8),
                    (2, 6),
                ],
                ink,
            )
            fill(
                [
                    (-4, 9),
                    (-4, 18),
                    (-8 - walk, b - head - 6),
                    (-2, b - head - 4),
                    (6, b - head - 6),
                    (4, 15),
                    (5, 9),
                ],
                mid,
            )
            for k in [-3, -1, 2, 4]:
                path([(k, 16), (k * 1.5 - walk, b - head - 6)], shade, 1)
            path(
                [(-8 - walk, b - head - 6), (-1, b - head - 4), (6, b - head - 6)],
                gold,
                0.55,
            )
            for i in (-1, 1):
                q = i * walk * 2
                xx = i * 9 + q
                fill(
                    [
                        (i * 4, 7),
                        (i * 7, 8),
                        (xx + i * 2, 19 + q),
                        (i * 6 + q, 22 + q),
                        (i * 3, 13),
                    ],
                    shade,
                )
                path([(i * 5, 8), (i * 7, 10), (xx + i, 18 + q)], hi, 0.66)
                path([(i * 5, 11), (i * 7 + q, 19 + q)], mid, 3)
                path([(xx + i * 2, 18 + q), (i * 6 + q, 21 + q)], pale, 0.88)
                oval(x + xx, head + 21 + q, 1.35, 1.7, skin)
            if face != 3:
                path([(-4, 6), (2, 13)], cream, 1.3)
                path([(5, 7), (-4, 16)], hi, 1.6)
                path([(5, 6), (-4, 15)], cream, 0.48)
            box(x - 5, head + 15, 10, 2.6, wood)
            box(x - 5, head + 15, 10, 0.48, gold)
            oval(x + 1, head + 16, 1.3, 1, gold)
            if not idx:
                fill([(-6, 5), (5, 4), (6, 8), (0, 10), (-7, 8)], red)
                path([(-6, 5), (2, 7), (4, 6)], "#f89655", 1)
                s = 1
                fill(
                    [
                        (4 * s, 7),
                        (11 * s, 10 + walk),
                        (17 * s, 9 + walk),
                        (11 * s, 13),
                        (17 * s, 16),
                        (10 * s, 15),
                        (3 * s, 8),
                    ],
                    "#b7442c",
                )
                path([(5 * s, 8), (11 * s, 11 + walk), (16 * s, 10 + walk)], gold, 0.6)
            # Black topknot and ribbon, jade hairpin or traveller's rain hat.
            oval(x, head, 5.9, 7.4, hair)
            oval(x, head - 3, 6.1, 5.8, hair)
            if face != 3:
                z = x
                oval(z, head + 1.55, 4.65, 5.52, "#a67554")
                oval(z - 0.25, head + 1.3, 4.22, 5, skin)
                for i in [-1, 1]:
                    line(z + i * 1.1, head + 0.75, z + i * 3.5, head + 0.17, ink, 0.6)
                    oval(z + i * 2.25, head + 1.8, 0.63, 0.81, ink)
                line(z - 0.7, head + 4.65, z + 1.1, head + 4.6, "#904f3e", 0.42)
                fill(
                    [
                        (-5, -4),
                        (-3, -6),
                        (5, -5),
                        (5, 1),
                        (1, -1),
                        (0, -3),
                        (-4, 1),
                        (-4, 5),
                    ],
                    hair,
                )
                if idx in [2, 6]:
                    fill([(-3, 5), (1, 4), (4, 5), (0, 11)], "#63534b")
            else:
                fill(
                    [(-5, -1), (4, -1), (3, 9), (5, 15), (0, 13), (-2, 15), (-4, 6)],
                    hair,
                )
                path([(-3, -1), (-2, 7), (2, 13)], "#48404a")
            if idx in [2, 4, 6]:
                fill([(-11, -1), (0, -10), (11, -1), (4, 1), (-6, 0)], ink)
                fill([(-10, -2), (0, -10), (10, -2), (4, 0), (-6, -1)], "#aa7848")
                for i in range(-8, 9, 2):
                    path([(0, -9), (i, -1)], gold, 0.46)
                path([(-10, -2), (1, -1), (10, -2)], wood, 1)
            else:
                oval(x - 1, head - 9, 3.15, 3.86, ink)
                path([(-5, -7), (2, -8)], red if idx == 0 else gold, 1.2)
                path([(-7, -8), (6, -9)], gold, 0.48)
                oval(x + 5, head - 9, 1.1, 1, "#67b6a5")
                for i in range(3):
                    path([(-5 + i, -2), (-4 + i, -5), (-1 + i, -7)], "#555050", 0.35)
                if idx in (1, 3):
                    oval(x - 5, head - 5, 2.5, 2, red)
                    oval(x - 5, head - 5, 1, 1, gold)
    save("actor" + str(idx), 0.37)


def scene(key, data):
    props = data["props"]
    assets = [key] + sorted({p[0] for p in props})
    ids = {v: i + 1 for i, v in enumerate(assets)}
    text = ["[gd_scene format=3]"] + [
        f'[ext_resource type="Texture2D" path="res://images/world/{v}.png" id="{ids[v]}"]'
        for v in assets
    ]
    text += [
        '[node name="Map" type="Node2D"]\ntexture_filter = 2\ny_sort_enabled = true',
        f'[node name="Ground" type="Sprite2D" parent="."]\nscale = Vector2({1 / S}, {1 / S})\ncentered = false\ntexture = ExtResource("1")\nz_index = -2',
    ]
    if key == "village":
        text[1:1] = [
            '[ext_resource type="Shader" path="res://scenes/world/river.gdshader" id="river"]'
        ]
        text.insert(
            -2,
            '[sub_resource type="ShaderMaterial" id="Water"]\nshader = ExtResource("river")',
        )
        text[-1] += '\nmaterial = SubResource("Water")'
    canvas(*data["size"])
    for i, (kind, x, y, w, h) in enumerate(props):
        if key == "village":
            depth = max(16, h * 0.78)
            poly(
                [
                    (x - w, y - h * 0.6),
                    (x + w, y - h * 0.7),
                    (x + w - depth * 0.6, y + depth * 0.6),
                    (x - w - depth * 0.65, y + depth * 0.5),
                ],
                "#2d253754",
            )
        oval(x + 2, y - 1, w + 8, max(4, h // 4), "#17192290")
        text.append(
            f'[node name="{kind}_{i}" type="Sprite2D" parent="."]\nposition = Vector2({x}, {y})\nscale = Vector2({1 / S}, {1 / S})\ntexture = ExtResource("{ids[kind]}")\noffset = Vector2(0, {-Image.open(OUT / (kind + ".png")).height / 2})'
        )
    shadows = img.filter(ImageFilter.GaussianBlur(4 * S))
    shadows.save(OUT / (key + "_shadows.png"))
    text.insert(
        1,
        f'[ext_resource type="Texture2D" path="res://images/world/{key}_shadows.png" id="shadow"]',
    )
    text.append(
        f'[node name="Shadows" type="Sprite2D" parent="."]\nscale = Vector2({1 / S}, {1 / S})\ncentered = false\ntexture = ExtResource("shadow")\nz_index = -1'
    )
    (SCENES / (key + ".tscn")).write_text(
        "\n\n".join(text) + "\n", "utf8", newline="\n"
    )


if __name__ == "__main__":
    house(True)
    house(False)
    tree(True)
    tree(False)
    objects()
    village()
    shop_fronts()
    craft_props()
    for key in MAPS:
        if key != "village":
            room(key)
    for i in range(7):
        actor(i)
    life_art()
    for name, data in MAPS.items():
        scene(name, data)
