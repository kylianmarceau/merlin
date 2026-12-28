#!/usr/bin/env python3
"""Put this checkout's logo into an engine that was built with the one before.

    scripts/refresh_engine_artwork.py <scratch>/out/Release/Merlin.app --from v0.6.21

The logo is only pictures and outlines: icon files, resource packs and the
framework's compiled icon tables. When nothing else in the engine changed, this
writes into a copy of the last released engine exactly what a full Chromium
build would, in a minute instead of hours. It fails if any of the old artwork is
left, or if the engine isn't the one that --from describes. Stamp the engine
afterwards (scripts/stamp_build.py engine). Needs a Chromium checkout for grit's
pack format (CHROMIUM_DIR) and a Python with pillow.
"""
import argparse
import gzip
import importlib.util
import io
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import quote

from PIL import Image

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent
SRC = Path(os.environ.get('CHROMIUM_DIR', Path.home() / 'chromium')) / 'src'
sys.path.insert(0, str(SRC / 'tools/grit'))
from grit.format import data_pack, gzip_string  # noqa: E402
from grit.gather.chrome_scaled_image import _MoveSpecialChunksToFront as packed_png  # noqa: E402

FRAMEWORK = 'Contents/Frameworks/Merlin Framework.framework/Versions/Current'
PACKS = ('resources.pak', 'chrome_100_percent.pak', 'chrome_200_percent.pak')
ICON_SIZES = (15, 16, 20, 24, 32, 96)
# gfx::CommandType's places, from ui/gfx/vector_icon_types.h.
COMMANDS = re.findall(r'DECLARE_VECTOR_COMMAND\(([A-Z_]+)\)', (SRC / 'ui/gfx/vector_icon_types.h').read_text())
PNG = b'\x89PNG'


def mark(root):
    spec = importlib.util.spec_from_file_location(f'mark_{len(sys.modules)}', root / 'scripts/merlin_mark.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def icon_words(module, size):
    """A generated .icon file as the compiler lays it out: four bytes for each command and number."""
    words = b''
    for item in re.sub(r'//.*', '', module.vector_icon(size)).replace('\n', ' ').split(','):
        item = item.strip()
        if re.fullmatch('[A-Z_]+', item):
            words += struct.pack('<i', COMMANDS.index(item))
        elif item:
            words += struct.pack('<f', float(item.rstrip('f')))
    return words


class Outline:
    """Finds the old mark in a page or script, at any size and place, and draws the new one there."""

    def __init__(self, old, new):
        self.new = new
        self.whole = [(old.tile_svg().strip(), new.tile_svg().strip()), (old.mark_svg().strip(), new.mark_svg().strip())]
        self.whole += [(quote(a, safe=''), quote(b, safe='')) for a, b in self.whole]
        number = r'-?[\d.]+ -?[\d.]+'
        shape = ''.join(command + (number if values else '') for command, values in old.CONTOURS)
        self.path = re.compile(re.sub(rf'(?:L{re.escape(number)})+',
                                      lambda m: f'(?:L{number}){{{m[0].count("L")}}}', shape))

    def draw(self, match):
        numbers = [float(n) for n in re.findall(r'-?[\d.]+', match[0])]
        x, y = numbers[::2], numbers[1::2]
        side = max(max(x) - min(x), max(y) - min(y))
        left, top = (round((max(v) + min(v)) / 2, 2) - round(side, 2) / 2 for v in (x, y))
        return self.new._path(*self.new._fit(left, top, round(side, 2), 1))

    def swap(self, text):
        for old, new in self.whole:
            text = text.replace(old, new)
        return self.path.sub(self.draw, text)


def devtools_svg(svg):
    """An SVG as DevTools' build leaves it (scripts/build/optimize_images.js there)."""
    module = SRC / 'third_party/devtools-frontend/src/scripts/build/optimize_images.js'
    script = (f"import {{optimizeSvg}} from '{module.as_uri()}'; import {{readFileSync}} from 'node:fs';"
              "process.stdout.write(optimizeSvg(readFileSync(0, 'utf8'), 'devtools.svg'))")
    return subprocess.run(['node', '--input-type=module', '-e', script], input=svg.encode('utf8'), check=True,
                          capture_output=True).stdout


def unbrotli(data):
    return subprocess.run(['brotli', '-dc'], input=data[8:], capture_output=True, check=True).stdout


def brotli(data):
    """Two marking bytes and the length in six, as grit and DevTools pack it."""
    packed = subprocess.run(['brotli', '-c', '-q', '11'], input=data, capture_output=True, check=True).stdout
    return b'\x1e\x9b' + struct.pack('<Q', len(data))[:6] + packed


def pixels(data):
    picture = Image.open(io.BytesIO(data)).convert('RGBA')
    return picture.size, picture.tobytes()


def swaps(before, after):
    """{old picture: new file} for each overlay picture that changed, by its pixels or, for SVGs, its bytes."""
    found = {}
    for path in sorted((before / 'overlay').rglob('*')):
        now = after / path.relative_to(before)
        if path.suffix not in ('.png', '.svg') or 'mac' in path.parts or not now.is_file():
            continue
        old, new = path.read_bytes(), now.read_bytes()
        if old == new:
            continue
        key = pixels(old) if path.suffix == '.png' else old
        same = found.setdefault(key, new)
        if path.suffix == '.png' and pixels(same) != pixels(new):
            raise ValueError(f'{path.name} was drawn like another picture and no longer is')
    return found


def refresh_pack(path, pictures, outline):
    pack = data_pack.ReadDataPack(str(path))
    counts = {'pictures': 0, 'outlines': 0}
    for key, data in pack.resources.items():
        if data[:4] == PNG:
            new = pictures.get(pixels(data))
            if new is not None:
                # Packs for a scale lose a picture's private chunks; others hold the file as it is.
                pack.resources[key] = packed_png(new) if path.name != 'resources.pak' else new
                counts['pictures'] += 1
            continue
        if data[:2] == b'\x1e\x9b':
            text = unbrotli(data)
            if text in pictures:
                pack.resources[key] = brotli(pictures[text])
                counts['outlines'] += 1
            elif outline.path.search(text.decode('utf8', 'replace')):
                raise ValueError(f'{path.name} {key} holds the mark in a page packed with brotli')
            continue
        packed = data[:2] == b'\x1f\x8b'
        plain = gzip.decompress(data) if packed else data
        if plain in pictures:
            new = pictures[plain]
        else:
            try:
                text = plain.decode('utf8')
            except UnicodeDecodeError:
                continue
            new = outline.swap(text).encode('utf8')
        if new == plain:
            continue
        if len(new) == len(plain):
            # V8 takes a script's ready-made code for its own when the lengths agree.
            raise ValueError(f'{path.name} {key} kept its length: its stored code would still draw the old mark')
        pack.resources[key] = gzip_string.GzipString(new) if packed else new
        counts['outlines'] += 1
    data_pack.WriteDataPack(pack.resources, str(path), pack.encoding)
    return counts


def refresh_framework(path, old, new, outline):
    binary = path.read_bytes()
    size, count = len(binary), 0
    for dips in ICON_SIZES:
        before, after = icon_words(old, dips), icon_words(new, dips)
        if len(before) != len(after):
            raise ValueError(f'the new mark takes {len(after)} bytes in an icon table and the old one {len(before)}')
        count += binary.count(before)
        binary = binary.replace(before, after)
    if not count or len(binary) != size:
        raise ValueError("no icon tables of the old mark in the framework: is this the engine --from describes?")
    if outline.path.search(binary.decode('latin1')):
        raise ValueError('the framework holds the old mark as text, which only a build can change')
    path.write_bytes(binary)
    return count


def refresh_files(app, before, after):
    """The pictures that lie loose in the app and its helpers, each of which must be the old one."""
    theme = Path('overlay/chrome/app/theme')
    loose = {'app.icns': theme / 'merlin/mac/app.icns', 'Assets.car': theme / 'merlin/mac/Assets.car',
             'product_logo_32.png': theme / 'default_100_percent/merlin/product_logo_32.png'}
    count = 0
    for path in sorted(app.rglob('*')):
        if path.name in loose and path.is_file() and not any(p.is_symlink() for p in (path, *path.parents)):
            if path.read_bytes() != (before / loose[path.name]).read_bytes():
                raise ValueError(f"{path.relative_to(app)} isn't the old artwork")
            path.write_bytes((after / loose[path.name]).read_bytes())
            count += 1
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('app', type=Path)
    parser.add_argument('--from', dest='ref', required=True, help='the commit or tag the engine was built from')
    args = parser.parse_args()
    app = args.app.resolve()
    if app.is_relative_to('/Applications'):
        parser.error('work on a copy, not on the installed app')
    with tempfile.TemporaryDirectory() as temp:
        before = Path(temp)
        archive = subprocess.run(['git', '-C', str(ROOT), 'archive', args.ref, 'scripts/merlin_mark.py', 'branding',
                                  'overlay/chrome/app/theme', 'overlay/components'], capture_output=True, check=True).stdout
        subprocess.run(['tar', '-x', '-C', temp], input=archive, check=True)
        old, new = mark(before), mark(ROOT)
        outline, pictures = Outline(old, new), swaps(before, ROOT)
        pictures[devtools_svg(old.tile_svg())] = devtools_svg(new.tile_svg())
        framework = app / FRAMEWORK
        for name in PACKS:
            print(name, refresh_pack(framework / 'Resources' / name, pictures, outline))
        print('icon tables', refresh_framework(framework / 'Merlin Framework', old, new, outline))
        print('loose files', refresh_files(app, before, ROOT))
        for name in PACKS:
            left = refresh_pack(framework / 'Resources' / name, pictures, outline)
            if any(left.values()):
                raise ValueError(f'{name} still holds old artwork: {left}')


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(f'refresh_engine_artwork: {error}')
