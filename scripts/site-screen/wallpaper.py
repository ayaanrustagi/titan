"""Makes the day and the night desktop picture from one photo of a beach.

Usage: wallpaper.py <photo> <folder for the pictures>
Everything happens in linear light. The files hold pixels only, no metadata.
"""
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d, maximum_filter, median_filter, uniform_filter, zoom

SIZE = (2940, 1912)
LEFT = 330          # where the crop starts in the photo
HORIZON = 0.541     # the waterline, as a part of the height
SEED = 27


def to_linear(value):
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def to_screen(value):
    value = np.clip(value, 0, 1)
    return np.where(value <= 0.0031308, value * 12.92, 1.055 * value ** (1 / 2.4) - 0.055)


def smooth(low, high, value):
    x = np.clip((value - low) / (high - low), 0, 1)
    return x * x * (3 - 2 * x)


def light(picture):
    return picture @ np.array([0.2126, 0.7152, 0.0722])


def hexes(*colors):
    return [to_linear(np.array([int(c[i:i + 2], 16) for i in (0, 2, 4)]) / 255) for c in colors]


def load(path):
    photo = Image.open(path).convert("RGB")
    width = round(photo.height * SIZE[0] / SIZE[1])
    photo = photo.crop((LEFT, 0, LEFT + width, photo.height)).resize(SIZE, Image.LANCZOS)
    return to_linear(np.asarray(photo, dtype=np.float64) / 255)


def guided(value, guide, reach=9, trust=6e-4):
    """Smooths a value but keeps the edges that the guide has."""
    mean_g, mean_v = uniform_filter(guide, reach), uniform_filter(value, reach)
    spread = uniform_filter(guide * guide, reach) - mean_g ** 2
    slope = (uniform_filter(guide * value, reach) - mean_g * mean_v) / (spread + trust)
    return uniform_filter(slope, reach) * guide + uniform_filter(mean_v - slope * mean_g, reach)


def calm_color(picture):
    """Takes the coloured specks of the JPEG out of the hills and the water. The light stays sharp."""
    level = light(picture)
    shown = to_screen(picture)
    guide = to_screen(level)
    soft = np.stack([guide + guided(shown[..., c] - guide, guide) for c in range(3)], -1)
    out = to_linear(np.clip(soft, 0, 1))
    return out * (level / np.maximum(light(out), 1e-4))[..., None]


def without_shadows(level, rows):
    """Somebody's long shadow lies on the sand at the left edge. The sand around it gives the light back."""
    near, wide = gaussian_filter(level, (5, 50)), gaussian_filter(level, (90, 260))
    columns = np.linspace(0, 1, level.shape[1])[None, :]
    place = smooth(0.790, 0.800, rows) * (1 - smooth(0.88, 0.92, rows)) * (1 - smooth(0.28, 0.40, columns))
    return level * (1 + (np.clip(wide / np.maximum(near, 1e-4), 1, 3) - 1) * place)


def tidy_sand(level):
    """Weed and pebbles are dark specks. They stay as a hint, and the ripples of the sand stay whole."""
    around = 0.45 * gaussian_filter(level, (8, 34)) + 0.55 * gaussian_filter(level, (40, 160))
    grain = gaussian_filter(level, (0.8, 1.6)) / np.maximum(around, 1e-4) - 1
    fine = (level - gaussian_filter(level, 1.4)) / np.maximum(around, 1e-4)
    soft = grain / (1 + np.abs(grain) / np.where(grain < 0, 0.16, 0.30))
    # Real sand glitters a little; without these grains the smoothed ripples look like wood.
    grains = gaussian_filter(np.random.default_rng(SEED).normal(0, 1, level.shape), (0.6, 0.8)) * 0.055
    return around * (1 + 0.36 * soft + 0.45 * fine / (1 + np.abs(fine) / 0.10) + grains)


def even_sand(picture):
    """The photo has violet spots in the sand. The sand gets one calm, light colour."""
    height = picture.shape[0]
    rows = np.linspace(0, 1, height)[:, None]
    # The edge of the water rises a little to the right.
    shore = 0.785 - 0.013 * np.linspace(0, 1, picture.shape[1])[None, :]
    is_sand = smooth(shore, shore + 0.012, rows)[..., None]
    level = light(picture)
    color = picture / np.maximum(level[..., None], 1e-4)
    calm = np.stack([gaussian_filter(color[..., c], (60, 420), mode="nearest") for c in range(3)], -1)
    calm = 0.35 * calm + 0.65 * np.array([1.19, 0.98, 0.71])
    fine = tidy_sand(without_shadows(level, rows))[..., None]
    return picture * (1 - is_sand) + calm / light(calm)[..., None] * fine * is_sand


def even_hills(picture):
    """The hills have violet and green patches from the JPEG. Their light stays, their colour becomes the colour of the air."""
    height = picture.shape[0]
    rows = np.linspace(0, 1, height)[:, None]
    is_hill = ((1 - smooth(HORIZON - 0.003, HORIZON, rows)) * smooth(0.36, 0.38, rows))[..., None]
    level = light(picture)[..., None]
    color = picture / np.maximum(level, 1e-4)
    calm = np.stack([gaussian_filter(color[..., c], (9, 24), mode="nearest") for c in range(3)], -1)
    shade, sun = np.array([0.66, 1.05, 1.34]), np.array([1.20, 1.02, 0.60])
    around = gaussian_filter(level[..., 0], (30, 60))[..., None]
    lit = smooth(1.05, 1.9, gaussian_filter(level[..., 0], 1.2)[..., None] / np.maximum(around, 1e-4))
    town = 0.35 * smooth(0.488, 0.510, rows)[..., None]
    share = 0.34 + town
    calm = share * calm + (1 - share) * (shade * (1 - lit) + sun * lit)
    return picture * (1 - is_hill) + calm / light(calm)[..., None] * gaussian_filter(level[..., 0], 0.9)[..., None] * is_hill


def less_violet(picture):
    """The evening paints the foam violet. A day picture has it only as a trace."""
    violet = np.clip(np.minimum(picture[..., 0], picture[..., 2]) - picture[..., 1], 0, None)
    rows = np.linspace(0, 1, picture.shape[0])[:, None]
    water = smooth(HORIZON - 0.004, HORIZON, rows)
    out = picture.copy()
    out[..., 1] += violet * 0.75 * water
    return out


def without_specks(picture, sky):
    """Single white roofs high on the slope look like dust on the display. The slope around them takes their place."""
    height = picture.shape[0]
    top, bottom = int(height * 0.40), int(height * 0.484)
    part = picture[top:bottom]
    slope = np.stack([median_filter(part[..., c], 31) for c in range(3)], -1)
    is_speck = (light(part) > light(slope) * 1.9) & (sky[top:bottom] < 0.02)
    cover = np.clip(gaussian_filter(maximum_filter(is_speck.astype(float), 13), 2), 0, 1)[..., None]
    out = picture.copy()
    out[top:bottom] = part * (1 - cover) + slope * cover
    return out


def find_sky(picture):
    """How much of each pixel is sky, 0..1. Next to the ridge it is measured, not guessed, so there is no halo."""
    height, width = picture.shape[:2]
    glow = light(picture) ** (1 / 2.2)
    level = gaussian_filter(glow, 1.0)
    ridge = np.zeros(width, dtype=int)
    for x in range(width):
        column = level[:int(height * 0.6), x]
        step = np.convolve(column, [1, 1, 1, 0, 0, 0, -1, -1, -1], "same") / 3
        ridge[x] = int(np.argmax(step < -0.060)) or int(np.argmin(step))
    middle = np.array([np.median(ridge[max(0, x - 40):x + 41]) for x in range(width)])
    ridge = np.where(np.abs(ridge - middle) > 40, middle, ridge).astype(int)
    rows = np.arange(height)[:, None]
    columns = np.arange(width)
    above = level[np.clip(ridge - 14, 0, None), columns]
    below = level[np.clip(ridge + 14, None, height - 1), columns]
    above, below = gaussian_filter1d(above, 12), gaussian_filter1d(below, 12)
    measured = np.clip((glow - below) / np.maximum(above - below, 0.05), 0, 1)
    line = gaussian_filter1d(ridge.astype(float), 1.6)
    # Light grass just below the ridge is not sky.
    measured = smooth(0.12, 0.92, measured) * (1 - smooth(line + 0.5, line + 4.5, rows))
    sky = np.where(rows < ridge - 10, 1.0, measured)
    return gaussian_filter(sky, 0.75), ridge


def clean_sky(picture, sky):
    """The sky without the noise and the squares of the JPEG, also continued behind the hills."""
    weight = (sky > 0.995).astype(float)
    small, part = [], zoom(weight, 0.1, order=1)
    for channel in range(3):
        value = gaussian_filter(zoom(picture[..., channel] * weight, 0.1, order=1), (5, 16), mode="nearest")
        small.append(value / np.maximum(gaussian_filter(part, (5, 16), mode="nearest"), 1e-4))
    shape = picture.shape[:2]
    return np.stack([zoom(s, (shape[0] / s.shape[0], shape[1] / s.shape[1]), order=1) for s in small], -1)


def clean_edge(picture, sky):
    """Pixels on the ridge are part sky. They get the colour of the hill below, so that no old sky shines through."""
    solid = (sky < 0.02).astype(float)
    solid = np.minimum(solid, np.roll(solid, 3, 0))
    near = gaussian_filter(solid, 4)
    hill = np.stack([gaussian_filter(picture[..., c] * solid, 4) / np.maximum(near, 1e-3) for c in range(3)], -1)
    part = (smooth(0.0, 0.02, sky) * (near > 1e-3))[..., None]
    part = np.maximum(part, ((1 - solid) * (sky < 0.98) * (near > 1e-3))[..., None])
    return picture * (1 - part) + hill * part


def day(picture, sky, air):
    base = air * sky[..., None] + picture * (1 - sky[..., None])
    height, width = sky.shape
    rows = np.linspace(0, 1, height)[:, None]
    # More light on the ground than in the sky, as a camera with a graduated filter would see it.
    lift = 2.0 * sky + (1 - sky) * (2.15 + 2.7 * smooth(0.70, 0.98, rows))
    out = base * lift[..., None]
    grey = light(out)[..., None]
    out = grey + (out - grey) * (1.08 + 0.16 * sky[..., None])
    out *= np.array([1.0, 1.0, 1.03])
    # A soft shoulder keeps the glow at the horizon from burning out.
    shown = to_screen(1 - np.exp(-np.clip(out, 0, None) * 1.2))
    return shown - 0.03 * np.sin(2 * np.pi * shown) * (1 - 0.6 * sky[..., None])


def stars(shape, ridge):
    height, width = shape
    random = np.random.default_rng(SEED)
    field = np.zeros(shape)
    count = 150
    xs, ys = random.integers(3, width - 3, count), (random.random(count) * height * 0.38).astype(int)
    size = random.pareto(2.2, count) + 0.22
    for x, y, power in zip(xs, ys, np.minimum(size, 5)):
        if y < ridge[x] - 60 and y > 3:
            field[y, x] += power
    near = gaussian_filter(field, 1.05) * 4.2 + gaussian_filter(field, 2.8) * 1.6
    rows = np.linspace(0, 1, height)[:, None]
    # A star between two words of the menu bar looks like dust on the display.
    fade = (1 - smooth(0.12, 0.40, rows)) * smooth(0.042, 0.085, rows)
    return near * fade


def lamps(picture, sky):
    """The houses on the coast that the sun hits by day have their lamps on at night."""
    height, width = sky.shape
    level = light(picture)
    spot = np.clip(level - gaussian_filter(level, 9), 0, None)
    band = np.zeros(height)
    band[int(height * 0.485):int(height * (HORIZON - 0.004))] = 1
    spot *= gaussian_filter1d(band, 3)[:, None]
    peak = (spot == maximum_filter(spot, 11)) & (spot > 0.055)
    points = np.where(peak, np.minimum(spot, 0.35), 0)
    random = np.random.default_rng(SEED)
    return points * random.uniform(0.35, 1.0, points.shape)


def night(picture, sky, air, ridge):
    height, width = sky.shape
    rows, columns = np.linspace(0, 1, height)[:, None], np.linspace(0, 1, width)[None, :]
    top, middle, low = hexes("060c1d", "122242", "2a4569")
    down = np.clip(rows / 0.47, 0, 1)
    heaven = (top + (middle - top) * smooth(0, 0.72, down)[..., None]
              + (low - middle) * smooth(0.45, 1.05, down)[..., None])
    # What is left of the evening stays where the sun went down.
    heaven = heaven * (1 + 0.75 * (np.exp(-((columns + 0.05) / 0.42) ** 2) * down ** 2))[..., None]
    heaven = heaven + stars(sky.shape, ridge)[..., None] * np.array([0.10, 0.115, 0.14])

    level = light(picture)
    far = np.clip((rows * height - ridge[None, :]) / (HORIZON * height - ridge[None, :]), 0, 1)
    # A white roof in the sun is not a white roof at night.
    ground = np.minimum(level, 0.09) ** 1.05
    hills = (0.17 * ground + 0.0022)[..., None] * np.array([0.40, 0.68, 1.36])
    mist = np.array(hexes("203a5e")[0]) * (0.34 * smooth(0.15, 1.0, far) + 0.05)[..., None]
    hills = hills + mist * (1 - 0.35 * columns)[..., None]

    sheen = 0.75 + 0.75 * np.exp(-((columns - 0.40) / 0.30) ** 2)
    water = (0.74 * level ** 1.18 * sheen + 0.0055)[..., None] * np.array([0.31, 0.69, 1.56])
    sand = (0.36 * level ** 1.05 + 0.004)[..., None] * np.array([0.44, 0.74, 1.36])
    shore = smooth(0.755, 0.80, rows)[..., None]
    low_part = water * (1 - shore) + sand * shore
    is_low = smooth(HORIZON - 0.0012, HORIZON + 0.0012, rows)[..., None]
    land = hills * (1 - is_low) + low_part * is_low

    points = lamps(picture, sky)
    warm = np.array([1.0, 0.50, 0.15])
    shine = gaussian_filter(points, 1.15) * 9 + gaussian_filter(points, 5) * 14 + gaussian_filter(points, 26) * 22
    land = land + shine[..., None] * warm * 1.5 * (1 - is_low)
    streak = points.sum(0)
    streak = gaussian_filter1d(streak, 3.0) * 0.5 + gaussian_filter1d(streak, 14) * 0.9
    fall = np.exp(-np.clip(rows - HORIZON, 0, None) / 0.028) * (rows > HORIZON)
    ripple = np.clip(level / np.maximum(gaussian_filter(level, (1, 30)), 1e-4), 0.4, 2.2)
    land = land + (streak[None, :] * fall * ripple)[..., None] * warm * 0.09

    out = heaven * sky[..., None] + land * (1 - sky[..., None])
    return to_screen(1 - np.exp(-out * 1.25))


def save(shown, path):
    # Noise below one step of colour hides the bands that a dark sky gets in eight bits.
    noise = np.random.default_rng(SEED).triangular(-1, 0, 1, shown.shape[:2])[..., None] / 255
    Image.fromarray(np.uint8(np.clip(shown + noise * 0.8, 0, 1) * 255 + 0.5)).save(path)
    print("wrote", path)


def main():
    photo, folder = sys.argv[1:3]
    picture = even_sand(calm_color(load(photo)))
    sky, ridge = find_sky(picture)
    air = clean_sky(picture, sky)
    picture = clean_edge(without_specks(picture, sky), sky)
    picture = less_violet(even_hills(picture))
    save(day(picture, sky, air), f"{folder}/day.png")
    save(night(picture, sky, air, ridge), f"{folder}/night.png")


if __name__ == "__main__":
    main()
