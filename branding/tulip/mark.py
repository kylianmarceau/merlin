"""Draws branding/merlin-tulip.svg, the tulip in one colour: the logo's own outlines with a gap where one part lies
over another, as three polygons: the stem is part of the petal it hangs from. scripts/merlin_mark.py puts it on every
glyph and tile. Needs shapely.

    python3 branding/tulip/mark.py

It has 104 points and four closes, the last one spare. That takes exactly the room of the mark before it in Chromium's
compiled icon tables, so scripts/refresh_engine_artwork.py can put it into a built engine. Keep the counts."""
from pathlib import Path
from shapely.geometry import Polygon
from shapely.ops import unary_union
from geo import shapes

GAP, STEM, POINTS = 30, (482, 542, 930), {'centre': 24, 'left': 38, 'right': 42}
S = {n: Polygon(p[0]).buffer(0) for n, p in shapes().items()}
S['stem'] = Polygon([(STEM[0], 700), (STEM[1], 700), (STEM[1], STEM[2]), (STEM[0], STEM[2])])
S['right'] = unary_union([S['right'], S['stem']])
order, parts = ('centre', 'left', 'right'), {}
for i, n in enumerate(order):
    p = S[n]
    for over in order[i + 1:]: p = p.difference(S[over].buffer(GAP))
    parts[n] = max(p.geoms, key=lambda g: g.area) if p.geom_type == 'MultiPolygon' else p


def thinned(p, count):
    """The `count` corners that keep the outline best."""
    low, high = 0.0, 60.0
    for _ in range(60):
        mid = (low + high) / 2
        if len(p.simplify(mid).exterior.coords) - 1 > count: low = mid
        else: high = mid
    c = list(p.simplify(high).exterior.coords)[:-1]
    while len(c) < count:       # a tie dropped two at once: split the longest side
        k = max(range(len(c)), key=lambda k: (c[k][0] - c[k - 1][0]) ** 2 + (c[k][1] - c[k - 1][1]) ** 2)
        c.insert(k, ((c[k][0] + c[k - 1][0]) / 2, (c[k][1] + c[k - 1][1]) / 2))
    return c


d = ''
for n in order:
    c = thinned(parts[n], POINTS[n]); assert len(c) == POINTS[n]
    d += 'M' + 'L'.join(f'{x:.2f} {y:.2f}' for x, y in c) + 'Z'
d += 'Z'       # closing twice changes nothing
out = Path(__file__).resolve().parent.parent / 'merlin-tulip.svg'
out.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><path fill="#191A1C" d="{d}"/></svg>\n')
print(out.name, d.count('M') + d.count('L'), 'points')
