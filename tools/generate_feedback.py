"""Project-owned status icons and bootstrap feedback for missing assets."""
from pathlib import Path
import math
import random
import struct
import wave

ROOT = Path(__file__).resolve().parents[1]
ICONS = {
    "retain": '<path d="M12 10H36V41H12ZM7 16V45H31M19 21H29V31H19ZM22 21V17Q25 12 28 17V21"/>',
    "attack": '<path d="M12 39L38 8L42 5L43 12L18 40M9 28L25 43M8 44L16 35"/>',
    "energy": '<path d="M29 5L10 29H24L19 45L43 19H28Z"/>',
    "draw": '<path d="M13 12H36V44H13ZM7 36V6H30M22 23H28M25 20V31M21 27L25 32L29 27"/>',
    "discard": '<path d="M15 7H37V34H15ZM6 39V45H44V39M24 33V42M20 38L24 43L28 38"/>',
    "exhaust": '<path d="M17 7H37V27M17 20V7M10 43C0 30 22 28 22 17C25 23 36 25 30 34C40 31 44 40 34 45M20 43L24 34L29 43"/>',
    "no_draw": '<path d="M13 8H36V42H13Z"/><path d="M7 43L44 6" stroke-width="5"/>',
    "heal": '<path d="M20 8H30V20H42V30H30V42H20V30H8V20H20Z"/>',
    "scry": '<path d="M4 26Q25 3 46 26Q25 49 4 26Z"/><circle cx="25" cy="26" r="7"/>',
    "combo": '<path d="M7 35L18 24L27 29L41 10M28 10H41V23"/><path d="M9 43L20 32L29 37L44 20"/>',
    "clock": '<circle cx="25" cy="26" r="19"/><path d="M25 12V26L36 33"/>',
    "rest": '<path d="M34 7C9 3 4 30 17 40C27 48 39 43 44 34C25 39 18 17 34 7Z"/>',
    "settings": '<path d="M7 12H43M7 25H43M7 38H43"/><circle cx="17" cy="12" r="5" fill="#172333"/><circle cx="33" cy="25" r="5" fill="#172333"/><circle cx="21" cy="38" r="5" fill="#172333"/>',
    "guard": '<path d="M24 9L40 15V29Q36 40 24 45Q12 40 8 29V15Z"/><path d="M24 16V36M15 25H33"/>',
    "hunt": '<path d="M12 8L7 30L16 40L17 20M25 6L20 29L26 42L29 18M39 9L32 30L35 41L43 21"/>',
    "stun": '<path d="M8 13Q2 24 8 35M15 8Q8 24 15 40M33 8Q40 24 33 40M40 13Q46 24 40 35M27 8L19 25H29L21 41"/>',
    "exposed": '<path d="M24 8L40 15V29L32 39M18 42L8 29V15L19 10M28 9L19 22L29 27L20 43"/>',
    "radiance": '<circle cx="24" cy="24" r="10"/><path d="M24 3V9M24 39V45M3 24H9M39 24H45M9 9L14 14M34 34L39 39M9 39L14 34M34 14L39 9"/>',
}

def main():
    directory = ROOT / "images/status"
    directory.mkdir(exist_ok=True)
    for name, art in ICONS.items():
        debuff = name in ("stun", "exposed", "no_draw")
        color = "#dd91a3" if debuff else "#8ad7c6"
        border = 'stroke-dasharray="14 4"' if debuff else ''
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 52 52"><rect x="1" y="1" width="50" height="50" rx="3" fill="#172333" stroke="{color}" stroke-width="2" {border}/><g transform="translate(2 1)" stroke="{color}" fill="none" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round">{art}</g></svg>'
        (directory / f"{name}.svg").write_text(svg, encoding="utf-8")
    (directory / "energy_cost.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" width="90" height="64" viewBox="0 0 90 64"><rect x="1" y="2" width="88" height="60" rx="15" fill="#172333" stroke="#e8bd65" stroke-width="3"/><path d="M26 12L9 35H24L20 52L42 26H28Z" stroke="#8ad7c6" stroke-width="2" fill="none"/></svg>', encoding="utf-8")
    directory = ROOT / "audio/feedback"
    directory.mkdir(parents=True, exist_ok=True)
    for name, frequency, duration, noise_mix in [
        ("submit", 660, .10, 0), ("cancel", 240, .09, 0),
        ("status", 880, .26, .05), ("hit", 160, .15, .65),
        ("guard", 420, .22, .2), ("heavy", 90, .32, .55),
        ("charge", 120, .62, .25), ("ultimate", 58, .75, .7),
    ]:
        # Authored battle audio is produced by generate_battle_audio.py.
        if (directory / f"{name}.wav").exists():
            continue
        rng = random.Random(177)
        count = int(24000 * duration)
        samples = bytearray()
        filtered = 0.0
        for i in range(count):
            t = i / 24000
            u = i / count
            filtered = .72 * filtered + .28 * rng.uniform(-1, 1)
            tone = math.sin(2 * math.pi * frequency * t * (1 - .25 * u))
            envelope = min(t / .008, 1) * (1-u)**2
            sample = (tone*(1-noise_mix)+filtered*noise_mix) * envelope * .32
            samples += struct.pack("<h", int(sample*32767))
        with wave.open(str(directory / f"{name}.wav"), "wb") as out:
            out.setnchannels(1); out.setsampwidth(2); out.setframerate(24000); out.writeframes(samples)
    print(f"FEEDBACK_ASSETS_OK icons={len(ICONS)+1} sounds=8 project_owned=true")

if __name__ == "__main__":
    main()
