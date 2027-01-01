"""Compare native release binaries on the same saved benchmark inputs."""
from collections import Counter
from html import escape
import json
import os
from pathlib import Path
from statistics import median
import shutil
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

CASES = (
    ("core-analysis", "check"),
    ("core-analysis", "tests plan vitest --changed-file src/feature.ts"),
    ("graph-gates", "check"),
    ("graph-gates", "tests plan vitest --changed-file packages/core/src/core-0.ts"),
    ("graph-gates", "tests plan playwright --changed-file apps/web/app/area-0/item/0/page.tsx"),
)
ADDON = Path("candidate/target/x86_64-unknown-linux-gnu/release/libno_mistakes_napi.so")
CLI = Path("bin/no-mistakes.js")
BLOCKING = ("rules", "queues", "react", "codebase", "integration")


def findings(report):
    # Require a check report even when exit 1 indicates ordinary findings.
    categories = (*BLOCKING, "advisories")
    if not isinstance(report, dict) or "rules" not in report or any(
        not isinstance(report.get(key, []), list)
        or any(not isinstance(item, dict) for item in report.get(key, []))
        for key in categories
    ):
        raise ValueError("Invalid check report")
    # Mirrors CheckFailure::is_blocking, including the advisory .NET filter.
    if any(item.get("consumer") != "dotnet-test-filter" for item in report.get("incomplete", [])):
        raise ValueError("Incomplete check analysis")
    return Counter(
        f"{category} {json.dumps(item, sort_keys=True)}"
        for category in categories
        for item in report.get(category, [])
    )


def selected(report):
    tests = report.get("selected_tests") if isinstance(report, dict) else None
    if not isinstance(tests, list) or any(
        not isinstance(item, dict) or not isinstance(item.get("test_file"), str)
        for item in tests
    ):
        raise ValueError("Invalid plan report")
    return Counter({item["test_file"]: 1 for item in tests})


def compare(command, reports, times):
    project = findings if command == "check" else selected
    old, new = map(project, reports)
    lines = [f"- {item}" for item in sorted((old - new).elements())]
    lines.extend(f"+ {item}" for item in sorted((new - old).elements()))
    baseline, candidate = map(median, times)
    delta = candidate - baseline
    if abs(delta) * 10 > baseline:
        lines.append(f"Median {baseline:g} ms -> {candidate:g} ms ({delta / baseline:+.1%})")
        old_times, new_times = times
        paired = [new - old for old, new in zip(old_times, new_times, strict=True)]
        lines.append(f"Ranges {min(old_times):g}..{max(old_times):g} ms -> "
                     f"{min(new_times):g}..{max(new_times):g} ms")
        lines.append(f"Paired delta median {median(paired):+g} ms, "
                     f"range {min(paired):+g}..{max(paired):+g} ms")
    return "\n".join(lines) or "No output changes or median shifts over 10%"


def run(binary, fixture, command):
    args = [
        "node", binary, *command.split(),
        "--root", f"fixtures/performance/{fixture}", "--format", "json",
    ]
    start = perf_counter_ns()
    result = subprocess.run(args, stdout=subprocess.PIPE, timeout=60)
    elapsed = (perf_counter_ns() - start) / 1_000_000
    if command != "check" or result.returncode != 1:
        result.check_returncode()
    report = json.loads(result.stdout)
    # Validate measured runs as well as warmups, outside the timed interval.
    if command == "check":
        findings(report)
        if result.returncode and not any(report.get(key) for key in BLOCKING):
            raise ValueError(f"check failed without findings on {fixture}")
    else:
        selected(report)
    return report, elapsed


def measure(binaries, fixture, command):
    # Warm both binaries once, then alternate five fresh process pairs.
    reports = [run(binary, fixture, command)[0] for binary in binaries]
    times = [[], []]
    for _ in range(5):
        for index, binary in enumerate(binaries):
            _, elapsed = run(binary, fixture, command)
            times[index].append(elapsed)
    return compare(command, reports, times)


def main():
    # The published CLI runs the addon through its Node launcher.
    staged = Path("candidate/packages/no-mistakes-linux-x64-gnu/bin/no-mistakes.node")
    staged.parent.mkdir(exist_ok=True)
    shutil.copyfile(ADDON, staged)
    candidate = Path("candidate/packages/no-mistakes") / CLI
    with TemporaryDirectory() as directory:
        # Keep the published package isolated from workspace resolution.
        subprocess.run(
            ["pnpm", "add", "--ignore-scripts", "--config.minimumReleaseAge=0", "no-mistakes@latest"],
            cwd=directory, check=True,
        )
        package = (Path(directory) / "node_modules/no-mistakes").resolve()
        version = json.loads((package / "package.json").read_text())["version"]
        baseline = package / CLI
        lines = [
            f"Release {version} vs {os.environ['CANDIDATE_SHA']}",
            "Five alternating pairs after warmup. Median changes over 10% shown.",
        ]
        for fixture, command in CASES:
            result = measure((baseline, candidate), fixture, command)
            lines.extend(["", f"{fixture} / {command}", result])
        report = "\n".join(lines)
        print(report)
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            summary.write(f"<pre>{escape(report)}</pre>\n")


if __name__ == "__main__":
    main()
