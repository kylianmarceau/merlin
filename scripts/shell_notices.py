#!/usr/bin/env python3
"""Add the shell's third-party notices to Chromium's credits, and check them.

    scripts/shell_notices.py --append-to credits.html    # add (or replace) the section
    scripts/shell_notices.py --check credits.html        # fail if a required credit is missing

Chromium's credits (scripts/licenses.sh) cover the engine. The shipped app
also contains the GPUI shell and the `merlin` command-line tool, both built
by Cargo outside Chromium's build. This adds:

- Merlin's NOTICE, which credits GPUI (Zed Industries) and the code adapted
  from Ardia;
- every crate the shell and the CLI link on Apple Silicon (`cargo metadata`,
  normal dependencies only: build scripts, procedural macros and tests don't
  ship), with the licence files from its source. GPUI's Apache-2.0 licence
  comes from its vendored copy in shell/third_party/gpui.

scripts/package_mac.sh runs both on the copy it puts in the DMG, so the
credits describe the shell being packaged.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from html import escape
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
THIRD_PARTY = REPO / 'shell/third_party'
# (workspace manifest, the package that ships): the shell and the bundled CLI.
SHIPPED = ((REPO / 'shell/Cargo.toml', 'merlin-shell'), (REPO / 'Cargo.toml', 'merlin'))
PLATFORM = 'aarch64-apple-darwin'
SECTION = 'merlin-shell-notices'
# Credits a release must carry: the shell's framework, its platform bindings
# and the code it adapts.
REQUIRED = {
    'GPUI': r'<h4>gpui</h4>',
    'Zed Industries': r'Zed Industries',
    'objc2': r'<h4>objc2</h4>',
    'Ardia': r'Ardia\s+\(https://github\.com/ardia-browser/ardia\)',
    'Chromium': r'Chromium',
}
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE."""
# For crates that declare one of these licences but ship no licence file.
STANDARD_TEXTS = {'MIT': MIT}
LICENCE_FILES = re.compile(r'^(licen[cs]e|copying|notice)([-_.][\w.-]*)?$', re.I)


def metadata(manifest: Path) -> dict:
    return json.loads(subprocess.run(
        ['cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', PLATFORM,
         '--manifest-path', str(manifest)], check=True, capture_output=True, text=True).stdout)


def shipped_packages(data: dict, root: str) -> list[dict]:
    """The packages `root` links: its normal dependencies, followed to the end.

    Merlin's own crates are left out (they are Merlin's, under its licence);
    path crates under shell/third_party, GPUI's, are kept.
    """
    packages = {package['id']: package for package in data['packages']}
    nodes = {node['id']: node for node in data['resolve']['nodes']}
    start = next(id for id, package in packages.items() if package['name'] == root and package['source'] is None)
    seen, queue = {start}, [start]
    while queue:
        for dep in nodes[queue.pop()]['deps']:
            if any(kind['kind'] is None for kind in dep['dep_kinds']) and dep['pkg'] not in seen:
                seen.add(dep['pkg'])
                queue.append(dep['pkg'])
    return [packages[id] for id in seen
            if packages[id]['source'] is not None or THIRD_PARTY in Path(packages[id]['manifest_path']).parents]


def licence_texts(package: dict) -> list[str]:
    directory = Path(package['manifest_path']).parent
    files = [item for item in sorted(directory.iterdir()) if item.is_file() and LICENCE_FILES.match(item.name)]
    if package.get('license_file'):
        files.append(directory / package['license_file'])
    # A vendored crate also carries its project's licence from above it.
    if THIRD_PARTY in directory.parents:
        for parent in directory.parents:
            if parent == THIRD_PARTY:
                break
            files.extend(item for item in sorted(parent.iterdir()) if item.is_file() and LICENCE_FILES.match(item.name))
    texts = []
    for path in files:
        try:
            text = path.read_text(errors='replace')
        except OSError:
            continue
        if text not in texts:
            texts.append(text)
    if not texts:
        licence = package.get('license') or 'no licence'
        # An expression such as "MIT OR Apache-2.0" (or the old "MIT/Apache-2.0")
        # is taken under the first alternative with a standard text.
        alternatives = re.split(r'\s+OR\s+|/', licence)
        chosen = next((name for name in alternatives if name in STANDARD_TEXTS), None)
        holder = ', '.join(package.get('authors') or []) or f'the {package["name"]} authors'
        texts.append(f'The crate includes no licence file; its Cargo.toml declares {licence}.\n\n' +
                     (f'Under {chosen}:\n\nCopyright (c) {holder}\n\n{STANDARD_TEXTS[chosen]}' if chosen else
                      f'See {package.get("repository") or "the crate"} for the licence text.'))
    return texts


def crates(shipped=SHIPPED) -> list[dict]:
    found = {}
    for manifest, root in shipped:
        for package in shipped_packages(metadata(manifest), root):
            key = (package['name'], package['version'])
            if key not in found:
                found[key] = {'name': package['name'], 'version': package['version'],
                              'licence': package.get('license') or '', 'homepage': package.get('repository') or '',
                              'texts': licence_texts(package)}
    return sorted(found.values(), key=lambda crate: (crate['name'], crate['version']))


def fragment(notice: str, linked: list[dict]) -> str:
    parts = [f'<section id="{SECTION}"><h2>Merlin\'s interface (GPUI shell) and command-line tool</h2>',
             '<h3>NOTICE</h3><pre>' + escape(notice) + '</pre>',
             '<h3>Rust crates</h3>']
    # Many crates share a licence text word for word; it is printed once.
    printed = {}
    for crate in linked:
        link = (f' <a href="{escape(crate["homepage"], quote=True)}">{escape(crate["homepage"])}</a>'
                if crate['homepage'].startswith(('https://', 'http://')) else '')
        parts.append(f'<h4>{escape(crate["name"])}</h4><p>{escape(crate["version"])} · '
                     f'{escape(crate["licence"])}{link}</p>')
        for text in crate['texts']:
            if text in printed:
                parts.append(f'<p>Licence text as for {escape(printed[text])} above.</p>')
            else:
                printed[text] = f'{crate["name"]} {crate["version"]}'
                parts.append(f'<pre>{escape(text)}</pre>')
    parts.append('</section>')
    return ''.join(parts)


def append(credits: Path, section: str) -> None:
    existing = credits.read_text()
    start = existing.find(f'<section id="{SECTION}">')
    if start >= 0:  # replace an earlier copy rather than repeat it
        end = existing.index('</section>', start) + len('</section>')
        existing = existing[:start] + existing[end:]
    end = existing.lower().rfind('</body>')
    if end < 0:
        if '<body' not in existing.lower():
            raise SystemExit('shell_notices: credits document has no body')
        end = len(existing)  # Chromium omits the optional closing tags
    credits.write_text(existing[:end] + section + existing[end:])


def missing(credits: Path) -> list[str]:
    text = credits.read_text()
    return [name for name, pattern in REQUIRED.items() if not re.search(pattern, text)]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--append-to', type=Path)
    parser.add_argument('--check', type=Path)
    args = parser.parse_args()
    if not (args.append_to or args.check):
        parser.error('provide --append-to or --check')
    if args.append_to:
        linked = crates()
        append(args.append_to, fragment((REPO / 'NOTICE').read_text(), linked))
        print(f'shell notices: NOTICE, {len(linked)} crates')
    if args.check:
        absent = missing(args.check)
        if absent:
            parser.exit(1, f'shell_notices: {args.check} has no credit for {", ".join(absent)}\n')
        print(f'notices include {", ".join(REQUIRED)}')


if __name__ == '__main__':
    sys.exit(main())
