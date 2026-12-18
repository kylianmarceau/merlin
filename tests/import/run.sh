#!/usr/bin/env bash
# Compile and exercise the reader using synthetic profiles only.
set -euo pipefail
cd "$(dirname "$0")/../.."
work="$(mktemp -d "${TMPDIR:-/tmp}/merlin-import.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
xcrun swiftc shell/native/OnboardingImport{,Bridge}.swift tests/import/SetupImportFixtures.swift -o "$work/fixtures"
"$work/fixtures"
