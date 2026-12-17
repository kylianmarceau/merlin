# GitHub release policy and installation

## Accepted release scope — 2026-11-02

Merlin will be distributed through GitHub Releases without a paid Apple
Developer account. Developer ID signing, Apple notarization and ticket
stapling are intentionally out of scope. They are not unfinished work or
release blockers. Do not recommend purchasing an account during progress
or readiness reviews unless the maintainer explicitly changes this decision.
This policy supersedes signing requirements in older plans and reviews.

Finish the implementation and its tests, build and package the distribution
app, and verify installation of the downloaded artifact. Free ad-hoc signing
where needed for Apple Silicon execution is allowed; it does not establish
a Developer ID identity or Apple notarization.

## Making a release

### Before the first release

- [x] Bundle ID: `io.github.kylianmarceau.merlin` (`MAC_BUNDLE_ID` in
  `overlay/chrome/app/theme/merlin/BRANDING`, chosen 2026-11-04). macOS
  keys permissions and some app data to it, so keep it for every later
  release. `package_mac.sh` refuses the old `local.*` placeholder.
- [x] The source repository and release downloads are public (2026-11-15).
  The public Homebrew tap is `kylianmarceau/homebrew-tap`.
- [x] GitHub private vulnerability reporting is enabled. The repository API
  confirmed the setting on 2026-12-04. Report issues privately using
  the link in [SECURITY.md](../SECURITY.md).

### Signing identity

An ad-hoc signature's designated requirement is a hash of the code
(`codesign -d -r- /Applications/Merlin.app` shows `cdhash H"…"` for 0.3.0),
so each new build looks like a different app to macOS: the keychain asks
again before Merlin can read "Chromium Safe Storage" (the name Chromium
 gives it), the key that encrypts
saved passwords and cookies, and camera, microphone and other privacy grants
reset. Releases are therefore signed with one self-signed certificate, which
makes the requirement `identifier "io.github.kylianmarceau.merlin" and
certificate leaf = H"…"`, the same for every build. Gatekeeper treats a
self-signed app like an ad-hoc one, so the Open Anyway steps don't change,
and no Apple account is involved.

Create it once, on the Mac that packages releases:

```bash
scripts/create_signing_identity.sh /Volumes/<offline drive>/merlin-signing.p12
```

It puts "Merlin Release Signing" in the login keychain and writes a
password-protected `.p12` backup. Package with
`MERLIN_SIGN_IDENTITY="Merlin Release Signing"`; `build-info.txt` records
the identity and the designated requirement, and packaging fails if a named
identity still produced a code-hash requirement.

Custody:

- The private key lives in the maintainer's login keychain and in the `.p12`
  backup, nowhere else. Keep the backup offline (an encrypted drive, not
  cloud storage or this repository) and its password in a password manager.
- To package on another Mac, import the backup there
  (`security import merlin-signing.p12 -k ~/Library/Keychains/login.keychain-db -T /usr/bin/codesign`)
  instead of creating a new identity.
- A new certificate changes the requirement once for everyone: users answer
  the keychain prompt and grant camera and microphone access again. Only do
  that if the key is lost or exposed, and say so in the release notes.
- If the key is exposed, someone could sign an app that macOS lets read
  Merlin's keychain item. Create a new identity, release with it, and tell
  users in the release notes.

History: the original certificate (0.3.0–0.5.31) was lost with its backup
in a laptop reset. 0.5.32 (2026-12-02) is the first release signed with its
replacement; its release notes ask users to install it manually once.
By the maintainer's choice, the replacement has no `.p12` backup: it exists
only in the login keychain of the Mac that packages releases. Export it
(Keychain Access, **My Certificates**, Export) before resetting or replacing
that Mac, or the next release changes the certificate again.

### Every release

1. Commit everything that should ship. `build-info.txt` records the commit
   and flags uncommitted changes.
2. Build. Needs about 50 GB free and several hours the first time:

   ```bash
   scripts/apply_overlay.sh
   scripts/build_release.sh
   ```

   This writes `out/Release/args.gn` from
   [`build/args.release.gn`](../build/args.release.gn): optimized,
   non-component, profile-guided (PGO) and with separate dSYMs. It then
   builds `chrome` and writes `credits.html`. The PGO profile comes with
   `gclient runhooks` once `~/chromium/.gclient` sets
   `"checkout_pgo_profiles": True` in `custom_vars`; the script stops with
   instructions if it is missing.
   Build the GPUI shell and assemble it with the engine:

   ```bash
   scripts/build_gpui_shell.sh
   python3 scripts/assemble_app.py \
     --engine-app ~/chromium/src/out/Release/Merlin.app \
     --shell-app shell/target/release/MerlinShell.app \
     --output apps/browser/build/assembled/Merlin.app
   ```

   The distribution app is `apps/browser/build/assembled/Merlin.app`.
   (`--shell react` assembles the React Native host instead, for a stable
   release from `main` until the switch.)
3. Test the assembled app: `scripts/check.sh`, then
   `scripts/run_e2e_tests.sh`, which also covers the ad blocker switched
   off, without lists, with a list that fails to load, before its rules
   are ready and overloaded (`test_adblock_states`). For the native
   blocker suite, run `autoninja -C ~/chromium/src/out/Release merlin_adblock_browser_tests`
   and then `MERLIN_BROWSER_TESTS_OUT=out/Release scripts/run_browser_tests.sh`.
   Record the result in the release notes. Run `python3 scripts/test_shell_update.py` on a macOS
   desktop session to exercise consecutive native updates with quarantine
   intact on the input images. The browser e2e runner clears quarantine from
   its own test copy at startup.
4. Smoke-test the assembled app: it opens, pages and video play,
   hints, the palette, splits and workspaces work, an extension installs,
   and it quits and relaunches cleanly.
5. Install the Finder image builder once with `pipx install dmgbuild==1.6.5`,
   then package the app.

   ```bash
   MERLIN_APP="$PWD/apps/browser/build/assembled/Merlin.app" \
   MERLIN_SIGN_IDENTITY="Merlin Release Signing" \
   MERLIN_VERSION=0.2.0 scripts/package_mac.sh
   ```

   It packages only an assembled app: the engine alone
   (`out/Release/Merlin.app`) is refused. Every packaged binary needs a dSYM
   with its UUID, from the engine's build directory or next to the shell
   (`build_gpui_shell.sh` writes its dSYMs); packaging fails naming any
   that has none. `build-info.txt` records
   the engine's and the shell's source commits from the assembly manifest,
   their lockfiles and binary UUIDs, and the packaging commit separately.

   It stamps `MERLIN_VERSION` into the app's `Info.plist` as `MerlinVersion`,
   which Settings › General › Updates compares with GitHub Releases, and as
   `CFBundleShortVersionString`, which Finder's Get Info shows; Chromium's
   version moves to `MerlinChromiumVersion`. Chromium reads its version from
   its framework's own `Info.plist`, which is untouched, and
   `CFBundleVersion` stays Chromium's build number for LaunchServices. Then it
   signs the app (`scripts/sign_app.py`: every binary and bundle, innermost
   first) with the hardened runtime and Chromium's entitlement files: camera,
   microphone, location, USB, Bluetooth, print and photos for the app, JIT
   for the renderer and GPU helpers. Every executable also has library
   validation turned off: it admits only code signed by the app's own team,
   and ad-hoc code has no team ID, so the shell could not load the
   framework without it. It checks the signature, and writes the DMG, its SHA-256 checksum,
   `build-info.txt` and a dSYM archive to `dist/<version>/`. Keep the dSYMs
   and build info for crash reports. Don't upload the dSYMs.
   To promote an unchanged beta, reuse that beta's compiled, assembled app
   and package it with the stable version. There is no need to recompile
   Chromium or the shell solely to remove a beta suffix. Keep the original
   source commit and matching dSYMs; verify the repackaged download.
6. Upload to a draft release. Edit
   [`RELEASE_NOTES.md`](RELEASE_NOTES.md) first if anything changed:

   ```bash
   gh release create v0.2.0 --draft --title "Merlin 0.2.0" \
     --notes-file docs/RELEASE_NOTES.md \
     dist/0.2.0/Merlin-0.2.0-arm64.dmg \
     dist/0.2.0/Merlin-0.2.0-arm64.dmg.sha256
   ```

   Beta versions use a suffix such as `0.3.0-beta.1` and `--prerelease`.
   The tag must identify the commit used to build the app; use `--target`
   with that commit when repackaging an older beta.
7. Run the install test below on the draft's download and record it in
   `dist/<version>/install-qualification.md`, then publish the stable
   draft as Latest:

   ```bash
   gh release edit v0.2.0 --draft=false --latest
   gh workflow run update-merlin.yml --repo kylianmarceau/homebrew-tap
   ```

   The tap also checks hourly for new stable releases. GitHub schedules
   can be delayed. Its updater validates the DMG checksum and commits the
   new cask version; beta releases and drafts are ignored.

### Install test

Every release is qualified on its own download before it is published:
a quarantined DMG on a fresh macOS account through Open Anyway, replacing the
previous version (profile, passwords without a keychain prompt, workspaces,
camera access kept), camera, microphone, screen sharing, location and
notification prompts, and one run on macOS 14 (a VM is fine). The checklist
is [install-qualification.md](install-qualification.md); packaging copies
it to `dist/<version>/install-qualification.md`, where the results are
recorded and kept with `build-info.txt`. Don't publish with a failed step.

If macOS reports the app as damaged, the signature is broken: don't publish.
Check `codesign --verify --deep --strict --verbose=2 /Applications/Merlin.app`.

### Security updates

The updater uses the published GitHub DMG and its matching `.sha256` file.
Keep both asset names produced by `scripts/package_mac.sh` and sign each
release with the existing release identity. The updater verifies the
checksum, bundle ID, exact version and release signature before restarting.
It clears quarantine from the verified replacement bundle before installing it.
Changing the release signing certificate requires a manual update once.

The targets in [SECURITY.md](../SECURITY.md) are three days for a Chromium
Stable security release and 24 hours when Google reports a fix for a bug
exploited in the wild.

`scripts/package_mac.sh` is the gate: it runs `scripts/check_upstream.py`
against the pin the engine was built with and refuses to package unless that
is the current Mac Stable release. `MERLIN_ALLOW_STALE_CHROMIUM=1` packages
anyway; `build-info.txt` then says so, and `dist/<version>/release-notes.md`,
the notes to upload, opens with a security notice. If the check itself
fails (no network), it refuses too.

### Security-only release

To meet those targets, a Chromium security update ships on its own, with no
feature work:

1. Branch from the last release's commit (or `main` if nothing unreleased is
   on it): `git switch -c security/<chromium version> <commit>`.
2. Bump the pin: update `UPSTREAM_PIN` to the version and commit
   `scripts/check_upstream.py` reports, and sync the checkout by the rebase
   procedure in [UPSTREAM.md](UPSTREAM.md#rebase-procedure).
3. Refresh the patches: `scripts/apply_patches.py`, then
   `scripts/verify_patches.sh`. Fix only what no longer applies.
4. Build: `scripts/build_release.sh`, `scripts/build_react_shell.sh` and
   assembly, as above.
5. Test: `scripts/check.sh` (which includes `pnpm ui:check` and `ui:test`)
   and `scripts/run_e2e_tests.sh`
   against the assembled app.
6. Package without the override and follow **Every release** from step 6,
   with release notes that name the Chromium version and its security fixes.
   Bump only the patch version (0.3.0 to 0.3.1).

If a rebase can't be finished in time, say so in a security advisory or
release note rather than packaging a stale engine silently.

## Installing an unnotarized GitHub release

### Homebrew

Requires an Apple Silicon Mac and macOS 14 Sonoma or later:

```bash
brew install --cask kylianmarceau/tap/merlin
```

Attempt to open Merlin, then approve it in **System Settings > Privacy &
Security > Open Anyway**, as described below. Homebrew preserves macOS
quarantine protections. Updates can be installed [from Settings](#updating-from-settings).
To upgrade with Homebrew:

```bash
brew update
brew upgrade --cask kylianmarceau/tap/merlin
```

The upgrade quits a running Merlin first. Profiles and configuration are
kept; `brew uninstall --zap --cask merlin` removes them with the app. To switch an existing manual install
to Homebrew, follow the [tap's adoption instructions](https://github.com/kylianmarceau/homebrew-tap#readme).

### Direct download

1. Download the macOS Apple Silicon artifact from Merlin's GitHub Releases.
   Check its version and requirements against the release notes. Compare
   its SHA-256 checksum with the `.sha256` file:
   `shasum -a 256 /path/to/downloaded-artifact`.
2. Open the DMG, then drag `Merlin.app` into `/Applications`. Eject the DMG.
3. Open Merlin from Applications. macOS blocks the first launch because
   Apple has not notarized the app.
4. After that attempt, open **System Settings > Privacy & Security**,
   find the message about Merlin, and click **Open Anyway**. Authenticate
   if prompted and confirm **Open**. Only approve a download you trust.

Apple documents this per-app exception in
[Open apps safely on your Mac](https://support.apple.com/en-gb/102445).
There is no need to disable Gatekeeper globally. If the exception is
unavailable or the app still fails to launch, report the exact message,
macOS version and release version.

A fresh profile opens above a dune basin in West Candor Chasma on Mars. Wind
carries sand over the foreground shelf and off the more distant crests. Piano strings swell as sand sweeps in
from the ridges, sky and foreground. They curl into a ribbon, and a soft upright
piano chord lands as the ribbon resolves into the falcon. Brush through the mark to leave a
wake. Hold to pause the film clock and make a wide horizontal drag to morph
between the mark and a ring. Release to let it finish. Merlin plays the filmed
version if the live renderer is unavailable.
The falcon stays interactive after the film. Scrolling dissolves the opening into the first setup question. Continue, Skip, and Back use the same scroll-driven transition between questions.
Press **M** to toggle sound or **Escape** to scroll directly to the first question. The sound
setting carries over to **Replay intro** on the source browser screen. With Reduce Motion on,
Merlin goes straight to setup.

The dune basin is an original landscape built into West Candor Chasma. Its
bedrock uses HiRISE stereo elevation and orthoimage PSP_001918_1735
(NASA/JPL/University of Arizona). The outer canyon uses MOLA elevation
(NASA/GSFC, MOLA Science Team). The survey tools are in
[`mars/`](../branding/onboarding/flight/mars). Two AI-generated material
studies of the modeled terrain add exposed strata, scree and sand ripples.
The live scene and the movie use the same 3D surface for the falcon's shadow,
windblown sheets of sand and individual bouncing grains. The upright piano
samples come from Simon Dalzell's recordings for the
[VS Chamber Orchestra Community Edition](https://github.com/sgossner/VSCO-2-CE),
released under CC0.

Choose a familiar browser preset or **Start from scratch**. **Review every setting**
opens every applicable question. **Continue** saves the current choices and
**Skip** moves to the next group. Scroll back up to revisit a completed question. Setup resumes where you left off after
quitting. The preview shows how your choices affect Merlin’s browser window.

Use **Import from…** to choose an installed browser profile and import
bookmarks, history, and saved open or pinned tabs where readable. macOS may
require permission to read Safari data. Category results show imported and
skipped items and let you retry errors. You can also open Merlin’s native
importers for HTML bookmarks and CSV passwords exported from your source
browser. Encrypted sessions may need to be exported by the source browser.

Setup can set Merlin as your default browser, add it to the Dock, or register
it as a login item after you select the option and continue. The seven-day
default browser trial prompts you locally after the trial. Setup also offers
to [install the CLI](#install-the-cli).

Choose **Start browsing** when you’re ready or **Take the Tour** to open
the offline keyboard guide. **Help › Keyboard Tutorial** opens it again.
**Copy setup code** transfers browser preferences and catalog favorites
between Merlin installations. Browser imports, the CLI install, and macOS
changes are confirmed on each Mac.

From a checkout, run `scripts/preview_onboarding.sh /path/to/Merlin.app`
to replay first launch using a temporary profile, configuration and workspace.

### Updating from Settings

Open **Settings › General**, click **Check Now**, then **Update and
Restart**. The optional **Check for updates automatically** switch checks
GitHub every eight hours while Merlin is open. The **Update channel** menu
controls whether the check includes beta releases.

Merlin updates the app bundle in place. The cask declares that Merlin can
update itself so Homebrew can account for that during upgrades. The bundle
version shown in Merlin can be ahead of Homebrew's version record.

### Repairing an update

macOS can run a quarantined app from a temporary read-only copy, called App
Translocation. Older versions of Merlin's updater can leave quarantine on
the app they install. If Settings only offers **View Release**, an update
says Merlin needs permission to write to its folder, or **Keep in Dock**
fails after an update, install the fixed release manually once.

1. Quit Merlin completely with **⌘Q** before replacing it.
2. For a Homebrew install, run `brew update` and
   `brew reinstall --cask kylianmarceau/tap/merlin` once the fixed release is
   in the tap. For a direct download, follow the [direct download steps](#direct-download)
   and choose **Replace** when Finder asks about the existing app.
3. Reopen Merlin from **Applications**. Approve **Open Anyway** if macOS
   asks. Keep the existing browser profile and configuration folders.

If you already have a trusted release in `/Applications/Merlin.app` and
need to recover that copy, quit Merlin completely first, then run:

```bash
xattr -rsd com.apple.quarantine /Applications/Merlin.app
```

Reopen Merlin from Applications. Removing quarantine repairs the current
copy. Install the fixed release manually once to get the corrected updater.

### Install the CLI

**Install Merlin CLI** in setup links the bundled `merlin` executable at
`~/.local/bin/merlin`. If you already completed setup, with Merlin installed
in `/Applications`, create the link from Terminal:

```bash
mkdir -p "$HOME/.local/bin"
ln -s /Applications/Merlin.app/Contents/Helpers/merlin "$HOME/.local/bin/merlin"
```

If your shell cannot find `merlin`, add
`export PATH="$HOME/.local/bin:$PATH"` to your shell configuration. Run
`merlin --help` to list the commands. If you used the previous `browserctl`
command in scripts or editor mappings, switch those invocations to `merlin`.
