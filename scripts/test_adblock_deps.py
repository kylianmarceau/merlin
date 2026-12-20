#!/usr/bin/env python3
"""Check same-version upgrades without downloading Chromium or running gnrt."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from prepare_adblock_deps import ensure_adblock_patch


class ExistingCrateTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='merlin-vendor-test-')
        self.addCleanup(temp.cleanup)
        self.src = Path(temp.name)
        root = self.src / 'third_party/rust/chromium_crates_io'
        self.vendor = root / 'vendor/adblock-v0_13'
        (self.vendor / 'src').mkdir(parents=True)
        self.patch = root / 'patches/adblock-v0_13/0001-borrow-verified-static-tables.patch'
        self.patch.parent.mkdir(parents=True)
        self.files = ['src/engine.rs', 'src/storage.rs']
        hunks = []
        for file in self.files:
            path = self.vendor / file
            path.write_text('before\n')
            name = path.relative_to(self.src)
            hunks.append(f'--- a/{name}\n+++ b/{name}\n@@ -1 +1 @@\n-before\n+after\n')
        self.patch.write_text(''.join(hunks))
        (self.src / 'crates.json').write_text(json.dumps([{
            'name': 'adblock',
            'rust_sources': {f: hashlib.sha256(b'before\n').hexdigest() for f in self.files},
            'gnrt_patched_sources': {f: hashlib.sha256(b'after\n').hexdigest() for f in self.files},
        }]))

    def test_upgrades_once(self):
        ensure_adblock_patch(self.src, self.src)
        self.patch.unlink()
        ensure_adblock_patch(self.src, self.src)
        for file in self.files:
            self.assertEqual((self.vendor / file).read_text(), 'after\n')

    def test_partial_or_edited_crates_are_preserved(self):
        for value in ('after\n', 'custom\n'):
            with self.subTest(value=value):
                (self.vendor / self.files[1]).write_text(value)
                with self.assertRaisesRegex(SystemExit, 'Unexpected adblock source edits'):
                    ensure_adblock_patch(self.src, self.src)
                self.assertEqual((self.vendor / self.files[0]).read_text(), 'before\n')
                self.assertEqual((self.vendor / self.files[1]).read_text(), value)

    def test_missing_patch_explains_how_to_prepare(self):
        self.patch.unlink()
        with self.assertRaisesRegex(SystemExit, 'apply_overlay'):
            ensure_adblock_patch(self.src, self.src)
