#!/usr/bin/env python3
"""Exercise bundle assembly with tiny fixtures; no compiler, build or signing."""
import plistlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from assemble_app import assemble
from source_state import mismatch, source_state


class AssemblyTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='merlin-assembly-test-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.engine = self.root / 'engine/Merlin.app'
        self.shell = self.root / 'shell/MerlinShell.app'
        self.output = self.root / 'result/Merlin.app'
        for app, executable, version in ((self.engine, 'Merlin', '13.0'), (self.shell, 'MerlinShell', '14.0')):
            (app / 'Contents/MacOS').mkdir(parents=True)
            (app / 'Contents/Resources').mkdir()
            (app / 'Contents/Frameworks').mkdir()
            binary = app / 'Contents/MacOS' / executable
            binary.write_text(executable)
            binary.chmod(0o755)
            with (app / 'Contents/Info.plist').open('wb') as stream:
                plistlib.dump({'CFBundleIdentifier': 'io.github.kylianmarceau.merlin',
                    'CFBundleExecutable': executable, 'CFBundleShortVersionString': '157.0',
                    'LSMinimumSystemVersion': version, 'NSCameraUsageDescription': 'Camera access'}, stream)
        framework = self.engine / 'Contents/Frameworks/Merlin Framework.framework'
        (framework / 'Versions/157/Helpers').mkdir(parents=True)
        (framework / 'Versions/157/Merlin Framework').write_text('engine')
        (framework / 'Versions/Current').symlink_to('157')
        (framework / 'Merlin Framework').symlink_to('Versions/Current/Merlin Framework')
        (framework / 'Versions/157/Libraries').mkdir()
        (framework / 'Libraries').symlink_to('Versions/Current/Libraries')
        (framework / 'Libraries/libaperitif.dylib').write_text('startup library')
        (framework / 'Versions/157/Helpers/fixture').write_text('helper')
        (self.engine / 'Contents/Resources/app.icns').write_text('icon')
        # Symbol validation is independent of filesystem assembly and requires
        # real built Mach-O products. Keep it mocked so tests never compile.
        symbols = patch('assemble_app.require_symbols')
        symbols.start()
        self.addCleanup(symbols.stop)
        dependencies = patch('assemble_app.subprocess.check_output',
            return_value='host:\n\t@executable_path/../Frameworks/Merlin Framework.framework/'
                         'Libraries/libaperitif.dylib (compatibility version 1.0.0, current version 1.0.0)\n')
        self.dependencies = dependencies.start()
        self.addCleanup(dependencies.stop)
        state = patch('assemble_app.source_state',
                      return_value={'sourceCommit': 'c' * 40, 'sourceChanges': None})
        state.start()
        self.addCleanup(state.stop)
        # Both products stamped at the checkout's commit, with their binaries unchanged since.
        self.stamps = {product: {'product': product, 'sourceCommit': 'c' * 40, 'sourceChanges': None,
                                 'uuids': [f'{product.upper()}-UUID']} for product in ('engine', 'shell')}
        self.stamp_problems = {'engine': None, 'shell': None}
        stamps = patch('assemble_app.read_stamp',
                       side_effect=lambda app, product: (self.stamps[product], self.stamp_problems[product]))
        stamps.start()
        self.addCleanup(stamps.stop)

    def test_manifest_records_the_source_commit(self):
        import json
        assemble(self.engine, self.shell, self.output)
        manifest = json.loads((self.output / 'Contents/Resources/merlin-shell-build.json').read_text())
        self.assertEqual(manifest['sourceCommit'], 'c' * 40)
        self.assertIsNone(manifest['sourceChanges'])

    def test_assembly_preserves_identity_helpers_and_sources(self):
        font_dir = self.shell / 'Contents/Resources/OnboardingFonts'
        font_dir.mkdir()
        (font_dir / 'Face.otf').write_bytes(b'font')
        shell_plist = self.shell / 'Contents/Info.plist'
        shell_info = plistlib.loads(shell_plist.read_bytes())
        shell_info['ATSApplicationFontsPath'] = font_dir.name
        shell_plist.write_bytes(plistlib.dumps(shell_info))
        assemble(self.engine, self.shell, self.output)
        with (self.output / 'Contents/Info.plist').open('rb') as stream:
            info = plistlib.load(stream)
        self.assertEqual(info['CFBundleExecutable'], 'Merlin')
        self.assertEqual(info['LSMinimumSystemVersion'], '14.0')
        self.assertEqual(info['NSCameraUsageDescription'], 'Camera access')
        fonts = self.output / 'Contents/Resources' / info['ATSApplicationFontsPath']
        self.assertEqual((fonts / 'Face.otf').read_bytes(), b'font')
        self.assertEqual((self.output / 'Contents/MacOS/Merlin').read_text(), 'MerlinShell')
        self.assertTrue((self.output / 'Contents/MacOS/Merlin').stat().st_mode & 0o111)
        self.assertEqual((self.engine / 'Contents/MacOS/Merlin').read_text(), 'Merlin')
        self.assertFalse((self.engine / 'Contents/Resources/main.jsbundle').exists())
        self.assertEqual((self.output / 'Contents/Resources/app.icns').read_text(), 'icon')
        self.assertNotIn('NSDockTilePlugIn', info)
        framework = self.output / 'Contents/Frameworks/Merlin Framework.framework'
        self.assertTrue((framework / 'Versions/Current').is_symlink())
        self.assertEqual((framework / 'Versions/Current/Helpers/fixture').read_text(), 'helper')

    def test_dock_tile_plugin_and_its_info_key_are_carried_over(self):
        plugin = self.shell / 'Contents/PlugIns/MerlinDockTile.plugin/Contents/MacOS'
        plugin.mkdir(parents=True)
        (plugin / 'MerlinDockTile').write_text('plug-in')
        info_path = self.shell / 'Contents/Info.plist'
        with info_path.open('rb') as stream:
            info = plistlib.load(stream)
        info['NSDockTilePlugIn'] = 'MerlinDockTile.plugin'
        with info_path.open('wb') as stream:
            plistlib.dump(info, stream)
        assemble(self.engine, self.shell, self.output)
        with (self.output / 'Contents/Info.plist').open('rb') as stream:
            self.assertEqual(plistlib.load(stream)['NSDockTilePlugIn'], 'MerlinDockTile.plugin')
        self.assertEqual((self.output / 'Contents/PlugIns/MerlinDockTile.plugin/Contents/MacOS/MerlinDockTile')
                         .read_text(), 'plug-in')

    def react_host(self):
        (self.shell / 'Contents/Frameworks/hermes.framework').mkdir()
        (self.shell / 'Contents/Resources/main.jsbundle').write_text('bundle')

    def test_the_gpui_shell_is_the_default_and_needs_no_javascript_bundle(self):
        import json
        assemble(self.engine, self.shell, self.output)
        manifest = json.loads((self.output / 'Contents/Resources/merlin-shell-build.json').read_text())
        self.assertEqual(manifest['architecture'], 'gpui')
        self.assertEqual((self.output / 'Contents/MacOS/Merlin').read_text(), 'MerlinShell')

    def test_the_react_host_needs_its_bundle_and_hermes(self):
        import json
        with self.assertRaisesRegex(ValueError, 'main.jsbundle'):
            assemble(self.engine, self.shell, self.output, shell='react')
        (self.shell / 'Contents/Resources/main.jsbundle').write_text('bundle')
        with self.assertRaisesRegex(ValueError, 'Hermes'):
            assemble(self.engine, self.shell, self.output, shell='react')
        (self.shell / 'Contents/Frameworks/hermes.framework').mkdir()
        assemble(self.engine, self.shell, self.output, shell='react')
        manifest = json.loads((self.output / 'Contents/Resources/merlin-shell-build.json').read_text())
        self.assertEqual(manifest['architecture'], 'react-native-macos')

    def test_the_react_host_is_not_taken_for_the_gpui_shell(self):
        self.react_host()
        with self.assertRaisesRegex(ValueError, 'React host'):
            assemble(self.engine, self.shell, self.output)
        self.assertFalse(self.output.exists())

    def test_collision_leaves_no_partial_output(self):
        (self.shell / 'Contents/Resources/app.icns').write_text('wrong icon')
        with self.assertRaisesRegex(ValueError, 'Conflicting resource'):
            assemble(self.engine, self.shell, self.output)
        self.assertFalse(self.output.exists())
        self.assertEqual((self.engine / 'Contents/Resources/app.icns').read_text(), 'icon')

    def test_allocator_bootstrap_must_load_first(self):
        bootstrap = self.dependencies.return_value.splitlines()[1]
        self.dependencies.return_value = f'host:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n{bootstrap}\n'
        with self.assertRaisesRegex(ValueError, 'allocator bootstrap'):
            assemble(self.engine, self.shell, self.output)
        self.assertFalse(self.output.exists())

    def test_component_engine_and_existing_destination_are_rejected(self):
        (self.engine.parent / 'args.gn').write_text('is_component_build = true\n')
        with self.assertRaisesRegex(ValueError, 'non-component'):
            assemble(self.engine, self.shell, self.output)
        self.assertFalse(self.output.exists())
        self.output.mkdir(parents=True)
        (self.output / 'keep').write_text('user file')
        with self.assertRaisesRegex(ValueError, 'already exists'):
            assemble(self.engine, self.shell, self.output)
        self.assertEqual((self.output / 'keep').read_text(), 'user file')

    def test_manifest_records_each_products_provenance(self):
        import json
        assemble(self.engine, self.shell, self.output)
        manifest = json.loads((self.output / 'Contents/Resources/merlin-shell-build.json').read_text())
        self.assertEqual(manifest['engine']['sourceCommit'], 'c' * 40)
        self.assertEqual(manifest['engine']['uuids'], ['ENGINE-UUID'])
        self.assertEqual(manifest['shell']['uuids'], ['SHELL-UUID'])
        self.assertIsNone(manifest['shell']['problem'])
        self.assertEqual(manifest['staleProducts'], [])
        self.assertIn('Cargo.lock', manifest['lockfiles'])
        self.assertIn('machoUUIDs', manifest)
        with (self.output / 'Contents/Info.plist').open('rb') as stream:
            self.assertNotIn('MerlinBuild', plistlib.load(stream))

    def test_a_product_from_another_commit_is_rejected(self):
        import assemble_app
        self.stamps['engine']['sourceCommit'] = 'a' * 40
        with patch.object(assemble_app, 'product_mismatch', wraps=assemble_app.product_mismatch), \
                patch('source_state.same_products', return_value=False):
            with self.assertRaisesRegex(ValueError, 'engine does not match this checkout: it was built from commit '
                                                    'aaaaaaaaaaaa, and its sources have changed since'):
                assemble(self.engine, self.shell, self.output)
        self.assertFalse(self.output.exists())

    def test_a_commit_that_changes_only_the_other_product_needs_no_rebuild(self):
        self.stamps['engine']['sourceCommit'] = 'a' * 40
        with patch('source_state.same_products', return_value=True) as same:
            assemble(self.engine, self.shell, self.output)
        from source_state import ENGINE_SOURCES
        self.assertEqual(same.call_args.args[1:], ('a' * 40, 'c' * 40, ENGINE_SOURCES))

    def test_a_product_rebuilt_after_its_stamp_is_rejected(self):
        self.stamp_problems['shell'] = 'it was rebuilt after it was stamped (its binary UUID changed)'
        with self.assertRaisesRegex(ValueError, 'GPUI shell does not match this checkout: it was rebuilt.*'
                                    'build_gpui_shell.sh'):
            assemble(self.engine, self.shell, self.output)

    def test_allow_stale_assembles_but_e2e_refuses_the_result(self):
        import json
        from source_state import mismatch
        self.stamp_problems['engine'] = 'it has no build stamp'
        assemble(self.engine, self.shell, self.output, allow_stale=True)
        manifest = json.loads((self.output / 'Contents/Resources/merlin-shell-build.json').read_text())
        self.assertEqual(manifest['staleProducts'], ['engine'])
        self.assertEqual(manifest['engine']['problem'], 'it has no build stamp')
        self.assertIn('--allow-stale', mismatch(manifest, {'sourceCommit': 'c' * 40, 'sourceChanges': None}))


class MatchDsymsTest(unittest.TestCase):
    """Packaging keeps a dSYM for every packaged binary, matched by UUID."""

    def setUp(self):
        import match_dsyms
        self.match = match_dsyms.match

    def test_every_binary_matched(self):
        lines, keep, missing = self.match(
            {'Contents/MacOS/Merlin': ['SHELL'], 'Contents/Frameworks/hermes.framework/Versions/0/hermes': ['H']},
            {'SHELL': Path('/b/MerlinShell.app.dSYM'), 'UNUSED': Path('/b/protoc.dSYM')})
        self.assertEqual(missing, [])
        self.assertEqual(keep, [Path('/b/MerlinShell.app.dSYM')])
        self.assertIn('SHELL  Contents/MacOS/Merlin  ->  MerlinShell.app.dSYM', lines)
        self.assertTrue(any('no dSYM (Hermes' in line for line in lines))

    def test_a_missing_dsym_fails(self):
        # The engine's Merlin.dSYM describes the engine executable that assembly replaces.
        _, _, missing = self.match({'Contents/MacOS/Merlin': ['SHELL']}, {'ENGINE': Path('/b/Merlin.dSYM')})
        self.assertEqual(missing, ['Contents/MacOS/Merlin (SHELL)'])


class SignAppTest(unittest.TestCase):
    """The hardened runtime's entitlements go to the right bundles, signed innermost first (C02)."""

    def test_order_and_entitlements(self):
        import sign_app
        with tempfile.TemporaryDirectory() as temp:
            app = Path(temp) / 'Merlin.app'
            helpers = app / 'Contents/Frameworks/Merlin Framework.framework/Versions/157/Helpers'
            for name in ('Merlin Helper (Renderer).app', 'Merlin Helper (GPU).app', 'Merlin Helper.app',
                         'Merlin Helper (Aperitif Renderer).app'):
                (helpers / name / 'Contents/MacOS').mkdir(parents=True)
            entitlements = Path('/chromium/chrome/app')
            order = sign_app.sign_order(app)
            self.assertEqual(order[-1], app)
            self.assertLess(order.index(helpers / 'Merlin Helper.app'),
                            order.index(app / 'Contents/Frameworks/Merlin Framework.framework'))
            chosen = lambda name: sign_app.entitlements_for(helpers / name, app, entitlements)
            self.assertEqual(sign_app.entitlements_for(app, app, entitlements).name, 'app-entitlements.plist')
            self.assertEqual(chosen('Merlin Helper (Renderer).app').name, 'helper-renderer-entitlements.plist')
            self.assertEqual(chosen('Merlin Helper (Aperitif Renderer).app').name,
                             'helper-renderer-entitlements.plist')
            self.assertEqual(chosen('Merlin Helper (GPU).app').name, 'helper-gpu-entitlements.plist')
            self.assertIsNone(chosen('Merlin Helper.app'))
            off = sign_app.with_library_validation_off(None, Path(temp))
            self.assertTrue(plistlib.loads(off.read_bytes())[sign_app.LIBRARY_VALIDATION])

    def test_executables_are_told_from_libraries(self):
        import sign_app
        for path, expected in ((Path('/bin/ls'), True), (Path('/usr/lib/libobjc.A.dylib'), False)):
            if path.exists() and path.stat().st_size > 4096:
                self.assertEqual(sign_app.is_executable(path), expected, path)


class SourceStateTest(unittest.TestCase):
    """The record e2e runs compare: commit plus a digest of uncommitted product changes."""

    def setUp(self):
        import subprocess
        temp = tempfile.TemporaryDirectory(prefix='merlin-source-state-')
        self.addCleanup(temp.cleanup)
        self.repo = Path(temp.name)
        self.git = lambda *args: subprocess.run(['git', '-C', str(self.repo), *args], check=True,
                                                capture_output=True, text=True).stdout.strip()
        self.git('init', '-q')
        (self.repo / 'overlay').mkdir()
        (self.repo / 'overlay/engine.cc').write_text('one')
        (self.repo / 'tests').mkdir()
        (self.repo / 'tests/test_x.py').write_text('test')
        self.git('add', '.')
        self.git('-c', 'user.name=t', '-c', 'user.email=t@example.invalid', 'commit', '-qm', 'start')

    def test_clean_checkout_matches_itself(self):
        state = source_state(self.repo)
        self.assertEqual(state, {'sourceCommit': self.git('rev-parse', 'HEAD'), 'sourceChanges': None})
        self.assertIsNone(mismatch(dict(state), state))

    def test_changes_outside_product_sources_do_not_count(self):
        clean = source_state(self.repo)
        (self.repo / 'tests/test_x.py').write_text('edited test')
        (self.repo / 'notes.md').write_text('untracked note')
        self.assertEqual(source_state(self.repo), clean)

    def test_uncommitted_product_changes_are_digested(self):
        clean = source_state(self.repo)
        (self.repo / 'overlay/engine.cc').write_text('two')
        edited = source_state(self.repo)
        self.assertIsNotNone(edited['sourceChanges'])
        self.assertIn('assembled without', mismatch(clean, edited))
        self.assertIn('no longer has', mismatch(edited, clean))
        self.assertIsNone(mismatch(edited, source_state(self.repo)))
        (self.repo / 'overlay/new.cc').write_text('untracked')
        self.assertIn('differ', mismatch(edited, source_state(self.repo)))

    def test_a_commit_that_changes_only_tests_needs_no_new_build(self):
        built = source_state(self.repo)
        commit = lambda message: self.git('-c', 'user.name=t', '-c', 'user.email=t@example.invalid',
                                          'commit', '-qam', message)
        (self.repo / 'tests/test_x.py').write_text('a new test')
        commit('test only')
        self.assertIsNone(mismatch(built, source_state(self.repo), self.repo))
        (self.repo / 'overlay/engine.cc').write_text('two')
        commit('engine change')
        self.assertIn('product sources differ', mismatch(built, source_state(self.repo), self.repo))
        # Without the repository to compare, any other commit is refused.
        self.assertIn('assembled from commit', mismatch(
            built, dict(source_state(self.repo), sourceCommit='f' * 40)))

    def test_other_commit_and_missing_records_are_refused(self):
        state = source_state(self.repo)
        self.assertIn('no assembly manifest', mismatch(None, state))
        self.assertIn('records no source commit', mismatch({'abi': 1}, state))
        self.assertIn('assembled from commit 0000000000', mismatch(
            {'sourceCommit': '0' * 40, 'sourceChanges': None}, state))


if __name__ == '__main__':
    unittest.main()
