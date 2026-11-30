"""Generate the flight's original snowfield geometry and two color maps."""
from math import cos, exp, sin, sqrt
from pathlib import Path
from struct import Struct
from subprocess import run

RESOURCES = Path(__file__).resolve().parents[3] / "packages/shell/macos/Onboarding"
VERTEX = Struct("<6f")


def waves(u, d):
    return sin(.68*u + .59*d) * cos(.12*u - .72*d)


def valley(u, d):
    return (-.60 + .20*sin(.44*d + .19*u) + .14*cos(.54*u - .15*d)
            + .065*waves(u, d) + .024*waves(2.6*u, 2.6*d)
            + 1.13*exp(-((u + 7.7) / 7.5)**2 - ((d - 11.0) / 8.3)**2)
            + .92*exp(-((u - 10.7) / 5.6)**2 - ((d - 5.1) / 6.2)**2))


def mountains(u, d):
    crest = -18.5 + 1.9*cos(u*.22) + 1.4*sin(u*.63)
    peaks = (4.6 + 1.35*cos((u + 10)*.23) + 1.06*cos((u + 10)*.45)
             + .60*sin(u*1.52) + .29*waves(u*2.85, d))
    front = exp(-abs(d - crest) / 4.8)
    back = exp(-abs(d + 33 + 2.0*sin(u*.38)) / 6.8)
    erosion = abs(sin(.84*u + .68*d + .67*sin(u*.65))*cos(.37*d + .64*u))
    height = -.52 + peaks*front + (4.4 + 1.6*cos((u - 16)*.30))*back
    face = height - (.34*erosion + .11*waves(u*2.3, d*2.3))*min(1.0, front + back)
    distance = max(0.0, min(1.0, (-d - 8.5) / 9.0))
    fade = distance*distance*(3.0 - 2.0*distance)
    return valley(u, d) - .12 + (face - valley(u, d) + .12)*fade


def mesh_layer(stream, bounds, resolution, height, tile):
    u0, u1, d0, d1 = bounds
    nu, nd = resolution
    diagonal = sqrt(2.0)
    rows = []
    for j in range(nd + 1):
        t = j / nd
        d = d0 + (d1 - d0)*t
        row = []
        for i in range(nu + 1):
            s = i / nu
            u = u0 + (u1 - u0)*s
            row.append(VERTEX.pack((u - d)/diagonal, height(u, d), (u + d)/diagonal, s, t, tile))
        rows.append(row)
    for row, next_row in zip(rows, rows[1:]):
        for i in range(nu):
            stream.write(b"".join((row[i], row[i+1], next_row[i],
                                   next_row[i], row[i+1], next_row[i+1])))


def color_map(name, bounds, height, base, relief, size=768):
    """Shade slopes from the upper right so the mesh reads through the mist."""
    u0, u1, d0, d1 = bounds
    pixels = bytearray()
    for y in range(size):
        d = d0 + (d1 - d0)*(y + .5)/size
        for x in range(size):
            u = u0 + (u1 - u0)*(x + .5)/size
            rise = height(u + .09, d - .04) - height(u - .09, d + .04)
            lighting = max(-1.0, min(1.0, rise*4.0))*relief
            grain = waves(u*6.1, d*7.5)*3.5 + waves(u*2.1, d*1.8)*2.8
            pixels.extend(max(0, min(255, round(channel + lighting + grain))) for channel in base)
    header = f"P6\n{size} {size}\n255\n".encode()
    run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "image2pipe", "-vcodec", "ppm",
         "-i", "-", "-frames:v", "1", "-q:v", "2", "-pix_fmt", "yuvj420p", RESOURCES / name], input=header + pixels, check=True)


def main():
    foreground = (-25, 25, -26, 23)
    background = (-37, 37, -66, -8.5)
    with (RESOURCES / "MerlinFlight.terrain").open("wb") as stream:
        mesh_layer(stream, foreground, (144, 112), valley, -1.0)
        mesh_layer(stream, background, (154, 84), mountains, 1.0)
    color_map("MerlinFlight.jpg", foreground, valley, (220, 224, 233), 26)
    color_map("MerlinFlight.ridge.jpg", background, mountains, (186, 193, 209), 51)


if __name__ == "__main__":
    main()
