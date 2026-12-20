"""Run paired BrowserBench and memory.desktop measurements on two Merlin builds.

Use the same Mac, power source, display settings and Chromium checkout. Close
build jobs first. Keep both apps unchanged through the end of the last round.
The results describe isolated background test windows and local workloads.
"""
from __future__ import annotations

import argparse
import csv
import json
import math
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import sys

from probe_desktop_memory import STORIES

SUITES = {"JetStream 3.0", "MotionMark 1.3.1", "Speedometer 3.1"}
PROBES = {"web": "probe_browserbench", "tm": "probe_desktop_memory"}
WITH_GIF = set(STORIES) | {"TrivialGifPageSharedPageState"}
STORY_SETS = (set(STORIES), WITH_GIF, WITH_GIF | {"TrivialFullscreenVideoPageSharedPageState"})


def measurements(path, group, settings):
    raw = path.read_text(errors="replace")
    if not re.search(r"^OK$", raw, re.MULTILINE):
        raise ValueError(f"{path} lacks a successful test result")
    rows = {}
    for line in raw.splitlines():
        # The first result can follow unittest's test name on the same line.
        try:
            row = json.loads(line[line.index("{"):])
        except ValueError:
            continue
        if group == "web" and "score" in row:
            key, value = row["suite"], row["score"]
            window = (row["environment"][1:], row["cadence"])
            if window[0][-1] != "visible" or settings.setdefault(key, window) != window:
                raise ValueError(f"{path} changed {key} viewport, visibility or cadence")
        elif group == "tm" and row.get("stage") == "memory.desktop":
            key, value = row["story"], row["private_bytes"] / 2**20
        else:
            continue
        if key in rows or not math.isfinite(value) or value <= 0:
            raise ValueError(f"{path} invalid or duplicate result for {key}")
        rows[key] = value
    expected = SUITES if group == "web" else settings.setdefault("stories", set(rows))
    if rows.keys() != expected or (group == "tm" and set(rows) not in STORY_SETS):
        raise ValueError(f"{path} inconsistent measurements {sorted(rows)}")
    return rows


def compare(folder, groups, rounds):
    settings, identity, pairs = {}, {}, {}
    for i in range(1, rounds + 1):
        for group in groups:
            samples = []
            for side in ("base", "new"):
                path = folder / f"{side}-{i}-{group}.log"
                header = path.read_text(errors="replace")[:2000]
                ids = tuple(re.findall(r"^  (?:host|framework): +(.+)$", header, re.MULTILINE))
                if len(ids) != 2 or identity.setdefault(side, ids) != ids:
                    raise ValueError(f"{path} missing or changed executable UUIDs")
                samples.append(measurements(path, group, settings))
            for key, before in samples[0].items():
                name = (key, "score" if group == "web" else "MiB")
                pairs.setdefault(name, []).append((before, samples[1][key]))
    return pairs


def write_report(folder, pairs):
    with (folder / "paired.csv").open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["workload", "unit", "round", "baseline", "candidate"])
        print(f"{'Workload':44s}  {'Before':>9s}  {'After':>9s}  {'Change':>8s}  {'Improved pairs':>14s}")
        for (key, unit), values in sorted(pairs.items()):
            for i, pair in enumerate(values, 1):
                writer.writerow([key, unit, i, *pair])
            a, b = map(median, zip(*values))
            wins = sum((y > x if unit == "score" else y < x) for x, y in values)
            print(f"{key:38s} {unit:5s}  {a:9.2f}  {b:9.2f}  {b/a - 1:+8.1%}  {wins:>11d}/{len(values)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rounds", default=4, type=int)
    parser.add_argument("--only", choices=PROBES)
    args = parser.parse_args()
    if args.rounds < 2 or args.rounds % 2:
        parser.error("Choose an even number of rounds to balance order.")
    builds = [("base", args.baseline.resolve()), ("new", args.candidate.resolve())]
    for _, app in builds:
        if not (app / "Contents/MacOS/Merlin").is_file():
            parser.error(f"Missing Merlin executable in {app}")
    args.output.mkdir(parents=True, exist_ok=False)
    groups = [args.only] if args.only else list(PROBES)
    settings = {}
    runner = Path(__file__).resolve().parents[2] / "scripts/run_e2e_tests.sh"
    for i in range(1, args.rounds + 1):
        for group in groups:
            for side, app in (builds if i % 2 else builds[::-1]):
                path = args.output / f"{side}-{i}-{group}.log"
                print(f"Running {PROBES[group]} on {app} ({path})", flush=True, file=sys.stderr)
                env = dict(os.environ, MERLIN_APP=str(app), MERLIN_E2E_DOMAIN_SUFFIX=f"pair{os.getpid()}")
                with path.open("x") as stream:
                    subprocess.run([runner, "--allow-other-build", PROBES[group]], env=env,
                                   stdout=stream, stderr=subprocess.STDOUT, check=True)
                measurements(path, group, settings)
    write_report(args.output, compare(args.output, groups, args.rounds))


if __name__ == "__main__":
    main()
