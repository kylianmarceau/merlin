"""Every colourway: tile, stem, and the three petals from back to front. One hex is enough for a petal; its
lighter, darker, warmer and cooler mixes are worked out in OKLCh. A tuple of five sets them by hand."""
import math
import numpy as np
from tint import lab, I1, I2, srgb


def lch2hex(L, C, h):
    for _ in range(40):     # pull the chroma in until the colour fits sRGB
        v = np.array([L, C * math.cos(h), C * math.sin(h)]); c = I1 @ (I2 @ v) ** 3
        if c.min() >= -.002 and c.max() <= 1.002: break
        C *= .96
    return '#%02X%02X%02X' % tuple(int(round(float(x) * 255)) for x in np.clip(srgb(np.clip(c, 0, 1)), 0, 1))


def paint(base, turn=22):
    if not isinstance(base, str): return base
    L, a, b = lab(base); C, h = math.hypot(a, b), math.atan2(b, a); sun = math.radians(70)
    d = (sun - h + math.pi) % (2 * math.pi) - math.pi; t = math.radians(turn)
    warm = h + math.copysign(min(abs(d), t), d); cool = h - math.copysign(t, d if abs(d) > .01 else 1)
    return (lch2hex(L * .80, C * .98, h), base, lch2hex(L + (.985 - L) * .46, C * .80, h),
            lch2hex(L * .97, C * .95, cool), lch2hex(min(.97, L * 1.03), C * 1.02, warm))


YELLOW = ('#E39A12', '#F8BE2C', '#FFE487', '#F2C93F', '#F59F1E')
PALE_YELLOW = ('#F2B733', '#FFDA6B', '#FFF1B8', '#FBE58A', '#FFC85A')
WAYS = [  # id, name, tile, stem, centre, left, right. The first is Merlin's default.
    ('paper', 'Paper', '#FAFAF9', ('#0A0A0B', '#191A1C', '#3E3F43', '#18191B', '#1B1A19'),
     ('#424448', '#6B6D71', '#9C9EA2', '#666A6F', '#6F6D6B'), ('#1A1B1D', '#323438', '#5E6065', '#2F3236', '#363432'), ('#060607', '#111214', '#33343A', '#101114', '#141312')),
    ('butter', 'Butter', '#F6DC95', ('#22513D', '#33714F', '#5F9B78', '#2C6460', '#5B8A4A'),
     ('#831833', '#B42A47', '#D84863', '#9C2A5C', '#CC3C3C'), ('#A82246', '#DB4462', '#F47A8B', '#C03C74', '#E8604C'), ('#E2574F', '#F48475', '#FFC6A8', '#E07884', '#FFB483')),
    ('poppy', 'Poppy', '#FBF0DF', '#3F7446', '#A61D22', '#DD3A2C', '#FA7352'),
    ('blush', 'Blush', '#F9D2D7', '#4C8760', '#B92F63', '#E9648F', '#FBAEC2'),
    ('raspberry', 'Raspberry', '#BCD8F6', '#2F7257', '#8C1041', '#D6205E', '#FD82A4'),
    ('sunshine', 'Sunshine', '#A6D3EE', '#37794A', ('#B8690C', '#DC8E16', '#F3B541', '#D59A22', '#DF7A17'), YELLOW, PALE_YELLOW),
    ('tangerine', 'Tangerine', '#12484F', '#6FAA76', '#BF4218', '#EF7B25', '#FFBE66'),
    ('parade', 'Parade', '#FAF2E4', '#2C8757', '#2C50C6', '#EC4C3B', YELLOW),
    ('mint', 'Mint', '#DDF1E5', '#2C6B49', '#0F6B60', '#27A38C', '#8ADCBF'),
    ('cobalt', 'Cobalt', '#D6E7F6', '#2B6B5C', '#17309A', '#2F5CDA', '#83B3F8'),
    ('lilac', 'Lilac', '#E7DEF7', '#4A8067', '#54329A', '#8159CB', '#C1A3F0'),
    ('crocus', 'Crocus', '#FBE6A0', '#3F7D58', '#58379F', '#9673DB', '#D1BBF8'),
    ('snow', 'Snow', '#8DB59B', '#2C5B3F', '#CDBFA2', ('#C9BA9C', '#EBE1CD', '#FFF9EC', '#D9DCCB', '#F3DDB4'), ('#DED2BA', '#FAF4E6', '#FFFFFF', '#E9ECDF', '#FFEBC8')),
    ('terracotta', 'Terracotta', '#D8704B', '#2F4F3B', '#84291B', '#F2AE86', '#FFE2C6'),
    ('night-queen', 'Queen of Night', '#F0B7AE', '#3E6B4C', '#2B1026', '#542246', '#8A4270'),
    ('midnight', 'Midnight', '#17203F', '#4F9B79', '#A3244A', '#E24A6B', '#FF9C86'),
    ('ink', 'Ink', '#18191C', '#5C6066', '#73767D', '#AEB1B6', '#F1F0EC'),
]
def palette(w):
    i, name, tile, *parts = w
    return dict(id=i, name=name, tile=tile, **{k: paint(v) for k, v in zip(('stem', 'centre', 'left', 'right'), parts)})
WAYS = [palette(w) for w in WAYS]
DARK = 'ink'     # what the default's Mac icon turns into in dark mode and in the tinted and clear styles
