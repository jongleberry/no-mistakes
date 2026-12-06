#!/usr/bin/env python3
"""Gate raw path string handling outside no-mistakes-invocation (#5824).

ast-grep scan runs with `no-raw-path-string-outside-platform-crate` turned off so
the shrink-only baseline does not fail raw scans. This script enforces:
- current violation counts per file equal `.ast-grep/raw-path-string-baseline.txt`
- when `--base <sha>` already has a baseline file, no new paths are introduced
  and no file's count increases relative to `--base`
- once the baseline reaches empty, no new paths may be added again
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / ".ast-grep" / "raw-path-string-baseline.txt"
RULE_PATH = ".ast-grep/rules/no-raw-path-string-outside-platform-crate.yml"
BASELINE_HEADER = (
    "# Shrink-only baseline for no-raw-path-string-outside-platform-crate (#5824).\n"
    "# Each entry is `<repo-relative-path> <count>`; entries and counts can only shrink.\n"
)


def git_env() -> dict[str, str]:
    env = os.environ.copy()
    env.pop("GIT_DIR", None)
    env.pop("GIT_WORK_TREE", None)
    return env


def run(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args,
        cwd=ROOT,
        env=git_env(),
        text=True,
        capture_output=True,
    )


def fail(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def scan_counts() -> dict[str, int]:
    proc = run(["ast-grep", "scan", "--rule", RULE_PATH, "--json=stream"])
    if proc.returncode not in (0, 1):
        sys.stderr.write(proc.stderr)
        sys.stderr.write(proc.stdout)
        raise SystemExit(proc.returncode or 1)
    rows = [line for line in proc.stdout.splitlines() if line.strip()]
    if proc.returncode == 1 and not rows and proc.stderr.strip():
        fail(f"ast-grep raw-path scan failed before producing findings: {proc.stderr.strip()}")
    counts: Counter[str] = Counter()
    for line in rows:
        row = json.loads(line)
        file_path = str(row["file"]).replace("\\", "/")
        counts[file_path] += 1
    return dict(sorted(counts.items()))


def parse_baseline_text(text: str, source: str) -> dict[str, int]:
    entries: dict[str, int] = {}
    for lineno, raw_line in enumerate(text.splitlines(), start=1):
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        parts = stripped.rsplit(maxsplit=1)
        if len(parts) != 2 or not parts[1].isdigit() or int(parts[1]) <= 0:
            fail(f"{source}:{lineno}: expected `<path> <positive-count>`, got {raw_line!r}")
        path, count = parts[0].replace("\\", "/"), int(parts[1])
        if path in entries:
            fail(f"{source}:{lineno}: duplicate baseline entry for {path}")
        entries[path] = count
    return entries


def read_baseline_at_base(base_sha: str) -> dict[str, int] | None:
    rel = BASELINE.relative_to(ROOT).as_posix()
    verify = run(["git", "rev-parse", "--verify", "--quiet", f"{base_sha}^{{commit}}"])
    if verify.returncode != 0:
        fail(f"invalid --base revision '{base_sha}': {verify.stderr.strip() or 'commit not found'}")
    exists = run(["git", "cat-file", "-e", f"{base_sha}:{rel}"])
    if exists.returncode != 0:
        return None
    proc = run(["git", "show", f"{base_sha}:{rel}"])
    if proc.returncode != 0:
        fail(f"failed to read {base_sha}:{rel}: {proc.stderr.strip()}")
    return parse_baseline_text(proc.stdout, f"{base_sha}:{rel}")


def write_baseline(counts: dict[str, int]) -> None:
    lines = [BASELINE_HEADER]
    for path, count in sorted(counts.items()):
        lines.append(f"{path} {count}\n")
    BASELINE.write_text("".join(lines), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", help="Git commit to enforce shrink-only against")
    parser.add_argument(
        "--update-baseline",
        action="store_true",
        help="Rewrite .ast-grep/raw-path-string-baseline.txt from current scan",
    )
    args = parser.parse_args()

    current = scan_counts()
    if args.update_baseline:
        write_baseline(current)
        return 0

    if not BASELINE.exists():
        fail(f"missing {BASELINE.relative_to(ROOT)}")

    recorded = parse_baseline_text(
        BASELINE.read_text(encoding="utf-8"),
        BASELINE.relative_to(ROOT).as_posix(),
    )

    if args.base:
        base_entries = read_baseline_at_base(args.base)
        if base_entries is not None:
            if not base_entries and current:
                added = ", ".join(sorted(current))
                fail(
                    "raw-path-string-baseline.txt is already empty at --base; "
                    f"no new violations allowed: {added}"
                )
            for path, count in sorted(current.items()):
                prev = base_entries.get(path)
                if prev is None:
                    fail(
                        f"{path}: new raw path string violation outside platform crate "
                        f"({count}); use RepoPath instead"
                    )
                if count > prev:
                    fail(
                        f"{path}: raw path string violations grew from {prev} to {count}; "
                        "counts can only shrink"
                    )

    if current != recorded:
        added_or_higher = [
            f"  +{path} (current={count}, baseline={recorded.get(path, 0)})"
            for path, count in sorted(current.items())
            if count > recorded.get(path, 0)
        ]
        stale_or_lower = [
            f"  -{path} (current={current.get(path, 0)}, baseline={count})"
            for path, count in sorted(recorded.items())
            if current.get(path, 0) < count
        ]
        details = "\n".join(added_or_higher + stale_or_lower)
        fail(
            "raw-path-string-baseline.txt disagrees with current scan "
            "(run `python3 .ast-grep/check-raw-path-strings.py --update-baseline` "
            f"after shrinking violations):\n{details}"
        )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
