"""Cuts the shots into cards with round corners: python3 pack.py <folder with the shots>. Needs Pillow."""
import sys
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "docs" / "images"
RADIUS, FINER = 44, 4

for shot in sorted(Path(sys.argv[1]).glob("*.png")):
    picture = Image.open(shot).convert("RGB")
    mask = Image.new("L", [side * FINER for side in picture.size])
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), RADIUS * FINER, fill=255)
    picture.putalpha(mask.resize(picture.size, Image.LANCZOS))
    picture.save(OUT / f"{shot.stem}.webp", quality=90, method=6)
