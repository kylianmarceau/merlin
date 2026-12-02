"""Bake the grain cloud and a signed distance field of Merlin's vector outline."""
import math
import random
import re
import struct
from pathlib import Path

root = Path(__file__).resolve().parents[3]
assets = root / 'packages/shell/macos/Onboarding'
outline = re.findall(r'[ML]([\d.]+) ([\d.]+)', (root / 'branding/merlin-falcon.svg').read_text())
points = [((float(x) - 585) * .00263, (680 - float(y)) * .00263) for x, y in outline]
if points[0] == points[-1]:
    points.pop()
# Walk both sides of the actual mark, from the hooked beak to the notch
# between the wing and the tail. Bake a constant-distance lookup for the GPU.
beak = outline.index(('1070', '628'))
notch = outline.index(('678', '679'))
edges = []
contour = bytearray()
samples = 512
for step in (-1, 1):
    i = beak
    segments = []
    total = 0.0
    while i != notch:
        x, y = points[i]
        i = (i + step) % len(points)
        dx, dy = points[i][0] - x, points[i][1] - y
        length = math.hypot(dx, dy)
        segments.append((x, y, dx, dy, length, total))
        total += length
    k = 0
    for j in range(samples):
        distance = total * j / (samples - 1)
        while k + 1 < len(segments) and distance > segments[k][5] + segments[k][4]:
            k += 1
        x, y, dx, dy, length, start = segments[k]
        u = (distance - start) / length
        # zw is velocity per unit of normalized path length. It preserves the
        # speed of a flake that leaves the edge on a tight turn.
        contour.extend(struct.pack('<4e', x + u*dx, y + u*dy, dx*total/length, dy*total/length))
    for x, y, dx, dy, length, start in segments:
        edges.append((x, y, dx, dy, length**2, step*start/total, step*length/total))
(assets / 'MerlinFlight.contour').write_bytes(contour)


def distance_to_mark(x, y):
    inside = False
    best = math.inf
    for a, b, dx, dy, square, start, span in edges:
        if (b > y) != (b + dy > y) and x < a + (y - b) * dx / dy:
            inside = not inside
        u = max(0, min(1, ((x - a) * dx + (y - b) * dy) / square))
        rx, ry = x - a - u * dx, y - b - u * dy
        dist = rx * rx + ry * ry
        if dist < best:
            best, nx, ny, station = dist, rx, ry, start + u*span
    d = max(.000001, math.sqrt(best)) * (-1 if inside else 1)
    return d, nx / d, ny / d, station


# The kernel interpolates distance and outward direction for the entire volume,
# including the air outside the outline, where loose grains re-enter the mark.
resolution, extent = 192, 2.45
field = bytearray()
for row in range(resolution):
    for col in range(resolution):
        x, y = ((2 * (v + .5) / resolution - 1) * extent for v in (col, row))
        d, nx, ny, _ = distance_to_mark(x, y)
        field.extend(struct.pack('<4e', nx, ny, d, 0))
(assets / 'MerlinFlight.sdf').write_bytes(field)

rng = random.Random(73091)
# Sample the silhouette more finely than the hidden layers inside the falcon.
spacing, layer_spacing = .0144, .01755
bevel, half_depth = .225, .265
grains = []
rows = math.ceil(max(abs(y) for _, y in points) / (.866 * spacing))
columns = math.ceil(max(abs(x) for x, _ in points) / spacing) + 1
for row in range(-rows, rows + 1):
    y = row * spacing * .866
    for col in range(-columns, columns + 1):
        x = (col + .5 * (row % 2)) * spacing
        d, nx, ny, station = distance_to_mark(x, y)
        if d >= 0:
            continue
        depth = half_depth - bevel + math.sqrt(bevel**2 - max(0, bevel + d)**2)
        layers = math.ceil(2 * depth / layer_spacing)
        for k in range(layers + 1):
            fraction = 2 * k / layers - 1
            px = x + spacing * rng.uniform(-.48, .48)
            py = y + spacing * rng.uniform(-.48, .48)
            z = depth * fraction + .09 * px * py + spacing * rng.uniform(-.27, .27)
            packed = struct.pack('<8h', *(round(v * 12000) for v in
                (px, py, z, rng.random(), nx, ny, d, station)))
            # Rank in the tilted ring's plane gives every grain a nearby angular
            # destination and distributes equal numbers around the full turn.
            angle = math.atan2(py * math.cos(.49) + z * math.sin(.49), px)
            grains.append((angle, packed))
grains.sort(key=lambda item: item[0])
(assets / 'MerlinFlight.grains').write_bytes(b''.join(packed for _, packed in grains))
print(f'{len(grains):,} grains')
