#!/usr/bin/env python3
"""Gate the ast-grep rules that have a shrink-only `<path> <count>` baseline.

It checks more than raw path strings: older branches and hooks call this name.

ast-grep scan runs with these rules turned off so their known violations do not
fail raw scans. For each rule in `GUARDS` this script enforces:
- current violation counts per file equal the rule's baseline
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
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


@dataclass(frozen=True)
class Guard:
    rule: str
    baseline: str
    issue: str
    subject: str
    fix: str

    @property
    def rule_path(self) -> str:
        return f".ast-grep/rules/{self.rule}.yml"

    @property
    def baseline_path(self) -> str:
        return f".ast-grep/{self.baseline}"

    @property
    def header(self) -> str:
        return (
            f"# Shrink-only baseline for {self.rule} ({self.issue}).\n"
            "# Each entry is `<repo-relative-path> <count>`; entries and counts can only shrink.\n"
        )


GUARDS = (
    Guard(
        rule="no-raw-path-string-outside-platform-crate",
        baseline="raw-path-string-baseline.txt",
        issue="#5824",
        subject="raw path string",
        fix="use RepoPath instead",
    ),
    Guard(
        rule="no-discarded-source-read",
        baseline="discarded-source-read-baseline.txt",
        issue="#8770",
        subject="discarded source read error",
        fix="report the unread file or return the error",
    ),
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


def scan_counts(guard: Guard) -> dict[str, int]:
    proc = run(["ast-grep", "scan", "--rule", guard.rule_path, "--json=stream"])
    if proc.returncode not in (0, 1):
        sys.stderr.write(proc.stderr)
        sys.stderr.write(proc.stdout)
        raise SystemExit(proc.returncode or 1)
    rows = [line for line in proc.stdout.splitlines() if line.strip()]
    if proc.returncode == 1 and not rows and proc.stderr.strip():
        fail(f"ast-grep {guard.rule} scan failed before producing findings: {proc.stderr.strip()}")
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


def read_baseline_at_base(guard: Guard, base_sha: str) -> dict[str, int] | None:
    rel = guard.baseline_path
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


def write_baseline(guard: Guard, counts: dict[str, int]) -> None:
    lines = [guard.header]
    for path, count in sorted(counts.items()):
        lines.append(f"{path} {count}\n")
    (ROOT / guard.baseline_path).write_text("".join(lines), encoding="utf-8")


def check(guard: Guard, base: str | None) -> None:
    current = scan_counts(guard)
    baseline = ROOT / guard.baseline_path
    if not baseline.exists():
        fail(f"missing {guard.baseline_path}")
    recorded = parse_baseline_text(baseline.read_text(encoding="utf-8"), guard.baseline_path)

    base_entries = read_baseline_at_base(guard, base) if base else None
    if base_entries is not None:
        if not base_entries and current:
            fail(
                f"{guard.baseline} is already empty at --base; "
                f"no new violations allowed: {', '.join(current)}"
            )
        for path, count in current.items():
            prev = base_entries.get(path)
            if prev is None:
                fail(f"{path}: new {guard.subject} violation ({count}); {guard.fix}")
            if count > prev:
                fail(
                    f"{path}: {guard.subject} violations grew from {prev} to {count}; "
                    f"counts can only shrink; {guard.fix}"
                )

    if current != recorded:
        added_or_higher = [
            f"  +{path} (current={count}, baseline={recorded.get(path, 0)})"
            for path, count in current.items()
            if count > recorded.get(path, 0)
        ]
        stale_or_lower = [
            f"  -{path} (current={current.get(path, 0)}, baseline={count})"
            for path, count in sorted(recorded.items())
            if current.get(path, 0) < count
        ]
        details = "\n".join(added_or_higher + stale_or_lower)
        fail(
            f"{guard.baseline} disagrees with the current scan. For a `+` entry, {guard.fix}. "
            "For a `-` entry, run `python3 .ast-grep/check-raw-path-strings.py "
            f"--update-baseline`:\n{details}"
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", help="Git commit to enforce shrink-only against")
    parser.add_argument(
        "--update-baseline",
        action="store_true",
        help="Rewrite every baseline from the current scan",
    )
    args = parser.parse_args()
    for guard in GUARDS:
        if args.update_baseline:
            write_baseline(guard, scan_counts(guard))
        else:
            check(guard, args.base)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
