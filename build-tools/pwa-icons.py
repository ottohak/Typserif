#!/usr/bin/env python3
"""Generate the PWA / home screen icons from static/favicon.png.

Run from the repository root:  python3 build-tools/pwa-icons.py
Requires Pillow. The mark from favicon.png is redrawn in white on the app's
dark tile colour, so the icons stay readable on light and dark backgrounds.
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / 'static' / 'favicon.png'
OUT = ROOT / 'static' / 'icons'

TILE = (24, 24, 27, 255)  # #18181b, same colour as the favicon mark
MARK = (255, 255, 255, 255)

# (file name, size in px, mark height as a fraction of the tile)
ICONS = [
    ('apple-touch-icon.png', 180, 0.62),
    ('icon-192.png', 192, 0.66),
    ('icon-512.png', 512, 0.66),
    ('icon-maskable-512.png', 512, 0.46),
]


def main() -> None:
    source = Image.open(SOURCE).convert('RGBA')
    alpha = source.getchannel('A')
    mark = source.crop(alpha.getbbox())
    white = Image.new('RGBA', mark.size, MARK)
    white.putalpha(mark.getchannel('A'))

    OUT.mkdir(parents=True, exist_ok=True)
    for name, size, height_ratio in ICONS:
        tile = Image.new('RGBA', (size, size), TILE)
        height = round(size * height_ratio)
        width = round(height * mark.width / mark.height)
        scaled = white.resize((width, height), Image.LANCZOS)
        tile.alpha_composite(scaled, ((size - width) // 2, (size - height) // 2))
        tile.convert('RGB').save(OUT / name, optimize=True)
        print(f'wrote {OUT / name} ({size}x{size})')


if __name__ == '__main__':
    main()
