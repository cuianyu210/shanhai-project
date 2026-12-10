"""Build Windows icon sizes from the checked-in application artwork."""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "images/branding/shanhai.png"
DESTINATION = ROOT / "images/branding/shanhai.ico"
SIZES = (16, 24, 32, 48, 64, 128, 256)


def main():
    with Image.open(SOURCE) as artwork:
        if artwork.width != artwork.height or artwork.width < 256:
            raise ValueError("Application artwork must be square and at least 256 px")
        artwork.convert("RGBA").save(
            DESTINATION, format="ICO", sizes=[(size, size) for size in SIZES]
        )
    with Image.open(DESTINATION) as icon:
        if icon.ico.sizes() != {(size, size) for size in SIZES}:
            raise ValueError("Generated ICO is missing a required size")
    print(f"Saved {DESTINATION.relative_to(ROOT)} ({len(SIZES)} sizes)")


if __name__ == "__main__":
    main()
