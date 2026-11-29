#!/usr/bin/env python3
"""Exercise the native updater with local, quarantined disk images on macOS."""

import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import time
import uuid


REPO = Path(__file__).resolve().parents[1]
QUARANTINE = "com.apple.quarantine"
QUARANTINE_VALUE = "0081;60512f20;Merlin updater test;"


def run(*args, **kwargs):
    return subprocess.run(args, check=True, timeout=60, **kwargs)


def make_app(root, binary, version, keychain, identity):
    app = root / "Merlin.app"
    contents = app / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy2(binary, contents / "MacOS/Merlin")
    (contents / "Resources/sealed").write_text("signed resource")
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": "io.github.kylianmarceau.merlin",
        "CFBundleExecutable": "Merlin",
        "CFBundleName": "Merlin Updater Test",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSUIElement": True,
        # As in Merlin: macOS quarantines the files this app writes.
        "LSFileQuarantineEnabled": True,
        "MerlinVersion": version,
    }))
    run("/usr/bin/codesign", "-s", identity, "--keychain", keychain, "--timestamp=none", app)
    return app


def make_release(directory, app, version):
    run("xattr", "-w", QUARANTINE, QUARANTINE_VALUE, app, app / "Contents/Resources/sealed")
    image = directory / f"Merlin-{version}-arm64.dmg"
    run("hdiutil", "create", "-quiet", "-srcfolder", app.parent, "-fs", "HFS+", "-format", "UDZO", image)
    run("xattr", "-w", QUARANTINE, QUARANTINE_VALUE, image)
    digest = hashlib.sha256(image.read_bytes()).hexdigest()
    image.with_suffix(".dmg.sha256").write_text(f"{digest}  {image.name}\n")


def wait_for_launch(root, version, *, previous=""):
    marker = root / f"started-{version}"
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        if (root / "install-error").exists():
            raise AssertionError((root / "install-error").read_text())
        if marker.exists():
            launch = marker.read_text()
            if launch != previous:
                pid, path, eligible = launch.splitlines()
                assert int(pid) > 1 and Path(path).resolve() == root / "Merlin.app" and eligible == "true", launch
                return launch
        time.sleep(0.05)
    error = root / "installer-error"
    raise AssertionError(f"Merlin {version} did not launch. Installer: {error.read_text() if error.exists() else 'no error'}")


def request(root, tag):
    pending = root / "request.pending"
    pending.write_text(tag)
    pending.rename(root / "update-request")


def check_updates(root, installed, executable):
    translocated = root / "AppTranslocation" / str(uuid.uuid4()) / "d/Merlin.app"
    shutil.copytree(installed, translocated)
    run(translocated / "Contents/MacOS/Merlin", "--probe")
    print("Translocated launches decline in-app installs.", flush=True)

    with subprocess.Popen([executable]) as process:
        try:
            wait_for_launch(root, "1.0.1")
            for version in ("1.0.2", "1.0.3"):
                request(root, f"v{version}")
                last_launch = wait_for_launch(root, version)
                attrs = run("xattr", "-rls", installed, capture_output=True, text=True).stdout
                assert QUARANTINE not in attrs, attrs
                print(f"Updated and relaunched at {version} without quarantine.", flush=True)

            (root / "reject-staged-update").touch()
            request(root, "v1.0.4")
            wait_for_launch(root, "1.0.3", previous=last_launch)
            error = (root / "installer-error").read_text()
            assert "release signature and version" in error and "quarantined=true" in error, error
            run("codesign", "--verify", "--strict", installed)
            print("Rejected a tampered replacement before clearing quarantine and reopened 1.0.3.", flush=True)
        finally:
            request(root, "quit")
            if process.poll() is None:
                process.wait(timeout=5)


def main():
    with tempfile.TemporaryDirectory(prefix="merlin-updater-") as work:
        work = Path(work).resolve()
        # Use a disposable keychain. The signing identity is never added to
        # the user's keychain search list or trusted by Gatekeeper.
        keychain = work / "test.keychain-db"
        identity = "Merlin Updater Test"
        password = "disposable-test-keychain"
        run("security", "create-keychain", "-p", password, keychain)
        try:
            run("security", "unlock-keychain", "-p", password, keychain)
            run(REPO / "scripts/create_signing_identity.sh", work / "identity.p12", env={
                **os.environ,
                "MERLIN_SIGN_KEYCHAIN": str(keychain),
                "MERLIN_SIGN_IDENTITY": identity,
                "MERLIN_SIGN_BACKUP_PASSWORD": password,
            })
            run("security", "set-key-partition-list", "-S", "apple-tool:,apple:,codesign:",
                "-s", "-k", password, keychain, stdout=subprocess.DEVNULL)
            binary = work / "fixture"
            run("xcrun", "swiftc", "-parse-as-library", REPO / "packages/shell/macos/ShellUpdate.swift",
                REPO / "tests/updater/Fixture.swift", "-o", binary)
            root = work / "install"
            installed = make_app(root, binary, "1.0.1", keychain, identity)
            releases = root / "releases"
            releases.mkdir()
            for version in ("1.0.2", "1.0.3", "1.0.4"):
                app = make_app(work / version, binary, version, keychain, identity)
                make_release(releases, app, version)
            check_updates(root, installed, installed / "Contents/MacOS/Merlin")
        finally:
            run("security", "delete-keychain", keychain)


if __name__ == "__main__":
    main()
