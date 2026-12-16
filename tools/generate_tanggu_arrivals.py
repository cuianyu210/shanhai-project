"""Bake player and village work gestures at 30 fps using the existing side-profile inks."""

import json
from math import pi, sin

import generate_tanggu as g


def pose(kind, x, b, t):
    # Local landmarks: feet at (0,0), mouth near (5,-33), shoulder near (-3,-27).
    lift = sin(pi * t) ** 2
    breath = 0.55 * sin(4 * pi * t)
    g.oval(x, b, 13, 3, "#10162355")
    g.oval(x, b, 8, 2, "#111c2566")
    g.profile(
        0,
        x,
        b,
        b - 37 + breath,
        1,
        0,
        ("#226564", "#90d5b1", "#142e39"),
        "#202032",
        True,
    )
    height = {"tea": 10, "herbs": 8.5, "silk": 5, "fruit": 12}[kind]
    u = x + 11 - 2 * lift
    v = b - 20 - height * lift + breath
    elbow = (x + 0.6 + 2.5 * lift, b - 17 - 3 * lift)
    shoulder = (x - 3, b - 27 + breath)
    grip = (u, v)
    g.stroke([shoulder, elbow, grip], g.ink, 7.2)
    g.stroke([shoulder, elbow, (u - 1, v)], "#20615b", 5.5)
    g.stroke(
        [(x - 5, b - 27), (elbow[0] - 2, elbow[1] + 1), (u - 2, v + 2)], "#8ac5a1", 0.84
    )
    g.line(u - 2.8, v - 2, u, v + 2, g.gold, 1.2)
    g.oval(u, v, 1.65, 1.68, "#ffc694")
    if kind == "tea":
        for k in range(2):
            steam = []
            for j in range(17):
                steam.append(
                    (u + 2 + k * 2 + sin(t * 14 + j * 0.36 + k), v - 4 - j * 0.52)
                )
            g.stroke(steam, "#fff7d199", 0.65)
        g.poly([(u - 2, v - 4), (u + 6, v - 4), (u + 4, v + 0.2), (u, v + 0.2)], g.ink)
        g.poly(
            [
                (u - 1.4, v - 3.6),
                (u + 5.4, v - 3.6),
                (u + 3.6, v - 0.4),
                (u + 0.2, v - 0.4),
            ],
            "#9fd4ba",
        )
        g.oval(u + 2, v - 4, 4.2, 1.25, g.cream)
        g.oval(u + 2, v - 4, 3.4, 0.77, "#b76823")
        g.line(u + 0.4, v - 0.2, u + 3.6, v - 0.2, g.gold, 0.8)
    elif kind == "fruit":
        g.line(u, v, u - 0.5, v - 3, g.wood, 0.6)
        for i in range(3):
            for j in range(2):
                g.oval(u - 1 + j * 1.5, v - 5 + i * 1.1, 1, 0.92, "#5d193e")
                g.oval(u - 1.22 + j * 1.5, v - 5.3 + i * 1.1, 0.41, 0.4, "#de6e6c")
        g.poly([(u, v - 6), (u + 3, v - 7), (u + 5, v - 6), (u + 2, v - 5)], "#628545")
    elif kind == "herbs":
        for j in range(3):
            top = u + j * 3 - 1 + sin(t * 9 + j)
            g.line(u, v + 2, top, v - 9, "#abc064", 0.73)
            g.poly(
                [(top, v - 8), (top - 4, v - 10), (top - 3, v - 7), (top, v - 6)],
                "#66ad66",
            )
            g.poly(
                [(top, v - 7), (top + 3, v - 9), (top + 2, v - 5), (top, v - 4)],
                "#39714b",
            )
            g.oval(top, v - 9, 1.3, 1.35, "#ffcb6a")
    else:
        ribbon = [(u + 8 + 1.2 * sin(j * 0.5 + t * 12), v + j) for j in range(19)]
        g.poly(
            [(u, v - 1)]
            + ribbon
            + [(a + 6, h) for a, h in reversed(ribbon)]
            + [(u + 1, v - 4)],
            "#9b3630",
        )
        g.stroke([(u, v - 2)] + ribbon, g.gold, 0.76)
        g.stroke([(a + 4, h) for a, h in ribbon], "#ef8371", 1.1)
        for j in (4, 11, 17):
            a, h = ribbon[j]
            g.oval(a + 2, h, 1, 1, g.cream)
        g.line(u - 1, v - 3, u + 14, v - 3, g.wood, 2)
        g.line(u - 1, v - 3.5, u + 14, v - 3.5, g.gold, 0.6)


def work(kind, idx, x, b, t):
    """A short continuous work cycle, authored around each resident's own silhouette."""
    mid, hi, shade = g.ROBES[idx]
    up = sin(pi * t) ** 2
    sway = sin(2 * pi * t)
    h = b - 37 + (5 if idx == 5 else 0) + 0.42 * sway
    hair = "#4d4843" if idx in (2, 6) else "#202032"
    g.oval(x, b, 13, 3, "#10162355")
    g.oval(x, b, 8, 2, "#111c2566")
    g.profile(idx, x, b, h, 1, 0, (mid, hi, shade), hair, True)
    u = x + 10
    v = h + 14

    def arm(a, c):
        elbow = (x + 1, h + 18)
        path = [(x - 3, h + 9), elbow, (a, c)]
        g.stroke(path, g.ink, 6.3)
        g.stroke(path, mid, 5.2)
        g.stroke([(x - 5, h + 10), (x, h + 20), (a - 1, c + 1.3)], hi, 0.9)
        g.line(a - 2, c - 2, a, c + 2, g.gold, 0.88)
        g.oval(a, c, 1.4, 1.55, "#f6bd8b")

    if kind == "read":
        v -= 4 + up * 2
        g.poly([(u - 2, v - 4), (u + 11, v - 7), (u + 9, v + 5), (u, v + 8)], g.cream)
        for i in range(3):
            g.line(
                u + 1 + i * 3,
                v - 2 - i * 0.8,
                u + 1 + i * 3,
                v + 3 - i * 0.6,
                g.wood,
                0.64,
            )
        g.box(u + 6, v + 2, 1.6, 1.7, g.red)
        arm(u, v + 4)
    elif kind == "water":
        v += 3 - 6 * up
        arm(u, v)
        g.stroke([(u - 4, v + 7), (u, v), (u + 5, v + 7)], g.wood, 1.2)
        g.poly(
            [(u - 5, v + 6), (u + 6, v + 6), (u + 5, v + 14), (u - 4, v + 14)],
            "#854623",
        )
        g.oval(u + 0.5, v + 6, 5.6, 1.88, g.ink)
        g.oval(u + 0.5, v + 6, 4.65, 1.2, "#7fdacc")
        for yy in [9, 12]:
            g.line(u - 4, v + yy, u + 5, v + yy, g.gold, 0.68)
        for j in range(2):
            g.oval(
                u + 6 + j * 2, v + 7 + ((t + j * 0.5) % 1) * 10, 0.54, 0.89, "#a2eef6"
            )
    elif kind == "sort":
        v += 6
        g.oval(u - 2, v + 1, 9, 4.6, g.wood)
        for i in range(9):
            g.oval(u - 9 + i * 1.6, v - 2 + (i % 2) * 1.2, 1.65, 1.8, "#8f233f")
            g.oval(u - 9 + i * 1.6, v - 3 + (i % 2) * 1.2, 0.71, 0.62, "#ed8062")
        g.poly([(u - 11, v), (u + 7, v), (u + 4, v + 6), (u - 8, v + 6)], "#b57945")
        for j in range(7):
            g.line(u - 10 + j * 2.5, v, u - 8 + j * 2, v + 5, g.gold, 0.6)
        arm(u - 3 + sway * 4, v - 1 - 7 * up)
        g.oval(u - 3 + sway * 4, v - 3 - 7 * up, 1.74, 1.8, "#af2135")
    elif kind == "fish":
        arm(x + 6, b - 20 + sway * 0.5)
    elif kind == "count":
        u -= 3 * sway
        arm(u, h - 1 + up * 3)
        g.line(u, h - 1 + up * 3, u + 1, h - 5 + up * 3, "#ffd39f", 1.35)
    else:
        v += 1
        for j in range(5):
            g.line(u - 5 + j * 3, v, u - 3 + j * 3, v + 12 + sway, g.cream, 0.55)
            g.line(
                u - 5 + j * 0.5,
                v + j * 3,
                u + 7 + j * 0.5,
                v + j * 3 + sway,
                g.gold,
                0.65,
            )
        arm(u + sway * 5, v + 2 + 3 * up)
        g.line(
            u + sway * 5,
            v + 2 + 3 * up,
            u + 4 + sway * 5,
            v - 2 + 3 * up,
            "#bcf4db",
            1.12,
        )


def bake_work():
    for r in json.loads((g.ROOT / "content/tanggu.json").read_text("utf8"))["people"]:
        if "work" not in r:
            continue
        kind = r["work"]["action"]
        g.canvas(56 * 6, 64 * 6)
        for frame in range(36):
            work(kind, r["look"], frame % 6 * 56 + 22, frame // 6 * 64 + 56, frame / 36)
        g.save("actor_" + kind, 0)


if __name__ == "__main__":
    bake_work()
    for kind in ["tea", "herbs", "silk", "fruit"]:
        g.canvas(56 * 12, 64 * 9)
        for frame in range(108):
            pose(kind, frame % 12 * 56 + 22, frame // 12 * 64 + 56, frame / 107)
        g.save("actor_" + kind, 0)
