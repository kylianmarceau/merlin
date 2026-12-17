#!/usr/bin/env python3
"""The shipped credits name the shell's crates, GPUI and Ardia (M26, C18)."""
import tempfile
import unittest
from pathlib import Path

import shell_notices


def package(name, source='registry+https://github.com/rust-lang/crates.io-index', manifest=None):
    return {'id': name, 'name': name, 'version': '1.0.0', 'source': source, 'license': 'MIT',
            'manifest_path': str(manifest or Path('/registry') / name / 'Cargo.toml')}


def node(id, *deps):
    return {'id': id, 'deps': [{'pkg': pkg, 'dep_kinds': [{'kind': kind}]} for pkg, kind in deps]}


class ShellNoticesTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='merlin-notices-test-')
        self.addCleanup(temp.cleanup)
        self.credits = Path(temp.name) / 'credits.html'
        # Chromium's credits leave out the optional closing tags.
        self.credits.write_text('<!doctype html><body><h1>Chromium</h1>')
        linked = [{'name': name, 'version': '1.0.0', 'licence': 'Apache-2.0', 'homepage': 'https://example.org',
                   'texts': ['Copyright Zed Industries, Inc.' if name == 'gpui' else 'Apache text']}
                  for name in ('gpui', 'objc2', 'taffy')]
        self.section = shell_notices.fragment((shell_notices.REPO / 'NOTICE').read_text(), linked)

    def test_chromium_credits_alone_miss_the_shell(self):
        self.assertEqual(shell_notices.missing(self.credits), ['GPUI', 'Zed Industries', 'objc2', 'Ardia'])

    def test_appended_credits_are_complete_and_appear_once(self):
        shell_notices.append(self.credits, self.section)
        shell_notices.append(self.credits, self.section)
        self.assertEqual(shell_notices.missing(self.credits), [])
        self.assertEqual(self.credits.read_text().count('id="merlin-shell-notices"'), 1)

    def test_a_shared_licence_text_is_printed_once(self):
        self.assertEqual(self.section.count('<pre>Apache text</pre>'), 1)
        self.assertIn('Licence text as for objc2 1.0.0 above.', self.section)

    def test_only_shipped_third_party_crates_are_credited(self):
        vendored = shell_notices.THIRD_PARTY / 'gpui/gpui/Cargo.toml'
        data = {
            'packages': [package('merlin-shell', None, shell_notices.REPO / 'shell/crates/merlin-shell/Cargo.toml'),
                         package('merlin-ui', None, shell_notices.REPO / 'shell/crates/merlin-ui/Cargo.toml'),
                         package('gpui', None, vendored), package('objc2'), package('cc'), package('proptest'),
                         package('unused')],
            'resolve': {'nodes': [node('merlin-shell', ('merlin-ui', None), ('cc', 'build'), ('proptest', 'dev')),
                                  node('merlin-ui', ('gpui', None)), node('gpui', ('objc2', None)),
                                  node('objc2'), node('cc'), node('proptest'), node('unused')]},
        }
        shipped = sorted(crate['name'] for crate in shell_notices.shipped_packages(data, 'merlin-shell'))
        self.assertEqual(shipped, ['gpui', 'objc2'])

    def test_vendored_gpui_carries_zeds_licence(self):
        gpui = package('gpui', None, shell_notices.THIRD_PARTY / 'gpui/gpui/Cargo.toml')
        gpui['license'] = 'Apache-2.0'
        texts = shell_notices.licence_texts(gpui)
        self.assertTrue(any('Apache License' in text for text in texts))
        self.assertTrue(any('Zed Industries' in text for text in texts))

    def test_a_crate_without_a_licence_file_gets_its_mit_alternative(self):
        with tempfile.TemporaryDirectory(prefix='merlin-crate-') as directory:
            crate = package('lyon_geom', manifest=Path(directory) / 'Cargo.toml')
            crate['license'] = 'Apache-2.0/MIT'
            crate['authors'] = ['Nicolas Silva']
            [text] = shell_notices.licence_texts(crate)
        self.assertIn('Under MIT', text)
        self.assertIn('Copyright (c) Nicolas Silva', text)
        self.assertIn('Permission is hereby granted', text)

    def test_notice_credits_gpui_and_ardias_new_home(self):
        notice = (shell_notices.REPO / 'NOTICE').read_text()
        self.assertIn('Zed Industries', notice)
        self.assertIn('https://github.com/ardia-browser/ardia', notice)
        self.assertNotIn('mantrakp04', notice)


if __name__ == '__main__':
    unittest.main()
