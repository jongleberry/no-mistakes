#!/usr/bin/env python3
"""Keep `evals/cases.csv`: one row per generated case, its metadata and its
latest measured result.

    python3 evals/cases_csv.py update --commit <sha> <report.json>...
    python3 evals/cases_csv.py check
    python3 evals/cases_csv.py stats [--group rules|skill] [--model <id>]

`update` adds a row for every generated case that has none, drops rows for
cases that no longer exist, refreshes the metadata columns from the generated
files, and replaces the result columns of every case the reports cover. Each
report must be complete (`partial: false`, no errored attempt). Pass the commit
the run measured: the report does not record it.

`check` fails when a generated case has no row, a row names no case, or a
row's metadata differs from the generated files. The unit tests run it.

`stats` prints, for the cases whose latest run used `--model` (default
`claude-sonnet-5-5`), the plain and priority-weighted pass rates of the plugin
arm with a 95% bootstrap interval over cases, how many cases meet
their target per priority, and loading per expected skill. Rows from different
runs are mixed only if every row carries the same agent and judge models.

The runner cannot run attempts in rounds, so no case stops early: every row is
a full run of the planned attempts.
"""
import csv
import json
import math
import pathlib
import random
import re
import sys

from summarize import _errors, _fired

ROOT = pathlib.Path(__file__).resolve().parent
CSV = ROOT / "cases.csv"

#: Pass-rate target and weight per priority (evals/AGENTS.md, "Priority").
TARGETS = {"critical": 80, "high": 70, "medium": 60, "low": 50}
WEIGHTS = {"critical": 4, "high": 3, "medium": 2, "low": 1}
Z = 1.959963984540054

META = ["case", "group", "kind", "priority", "weight", "target", "expected_skill"]
RESULT = [
    "run_date", "commit", "agent_model", "judge_model", "harness",
    "with_passed", "with_attempts", "with_low", "with_high",
    "loaded", "loaded_passed",
    "without_passed", "without_attempts", "without_low", "without_high",
    "verdict", "ceiling", "gap", "agent_cost", "judge_cost",
]
COLUMNS = META + RESULT


def wilson(passed: int, attempts: int) -> tuple:
    """The Wilson score 95% interval, as two whole percentages."""
    if attempts == 0:
        return "", ""
    rate = passed / attempts
    d = 1 + Z * Z / attempts
    c = (rate + Z * Z / (2 * attempts)) / d
    h = Z * math.sqrt(rate * (1 - rate) / attempts + Z * Z / (4 * attempts**2)) / d
    return round(100 * max(0.0, c - h)), round(100 * min(1.0, c + h))


def needed(target: int, attempts: int) -> int:
    """Passes needed to meet a percent target, in whole numbers."""
    return -(-target * attempts // 100)


def _tags(prompt: str) -> list:
    m = re.search(r"^tags: \[(.*)\]$", prompt, re.M)
    return [t.strip() for t in m.group(1).split(",")] if m else []


def _expected(case_dir: pathlib.Path) -> str:
    text = (case_dir / "graders" / "skill-fired.md").read_text()
    prefix = "(?:[\\w-]+:)?"
    if prefix not in text:
        return "no-mistakes"
    skill = text.split(prefix, 1)[1].split("\"'", 1)[0]
    return "any *-rules" if skill == "[\\w-]+-rules" else skill


def metadata() -> dict:
    """Metadata per generated case, read from the generated files."""
    rows = {}
    for prompt in sorted(ROOT.glob("*/prompt.md")):
        case_dir = prompt.parent
        tags = _tags(prompt.read_text())
        priority = next((t.removeprefix("priority-") for t in tags if t.startswith("priority-")), "")
        group = next((t for t in tags if not t.startswith("priority-") and t != "rules"), "")
        name = case_dir.name
        if "-neg-" in name or name.startswith("neg-hard"):
            kind = "should-not-fire"
        elif "-exception-" in name:
            kind = "exception"
        else:
            kind = "should-fire"
        rows[name] = {
            "case": name,
            "group": group,
            "kind": kind,
            "priority": priority,
            "weight": str(WEIGHTS.get(priority, "")),
            "target": str(TARGETS.get(priority, "")),
            "expected_skill": _expected(case_dir),
        }
    return rows


def read() -> dict:
    if not CSV.exists():
        return {}
    with CSV.open(newline="") as f:
        return {r["case"]: r for r in csv.DictReader(f)}


def write(rows: dict) -> None:
    with CSV.open("w", newline="") as f:
        w = csv.DictWriter(f, COLUMNS, lineterminator="\n")
        w.writeheader()
        for name in sorted(rows):
            w.writerow({c: rows[name].get(c, "") for c in COLUMNS})


def _passed(run) -> bool:
    graders = [g for g in run.get("graders", []) if g["name"] != "skill-fired"]
    return bool(graders) and all(g.get("passed") for g in graders)


def result(case: dict, report: dict, commit: str, target: int) -> dict:
    w = case["arms"].get("with", [])
    wo = case["arms"].get("without", [])
    loaded = [r for r in w if _fired([r])]
    wp, wop = sum(map(_passed, w)), sum(map(_passed, wo))
    row = {
        "run_date": report["startedAt"][:10],
        "commit": commit,
        # `--model` overrides the case's frontmatter model; the report records
        # the override only in the suite.
        "agent_model": report["suite"].get("modelOverride") or case.get("model", ""),
        "judge_model": report["suite"].get("judgeModel", ""),
        "harness": report.get("claudeVersion", ""),
        "with_passed": wp,
        "with_attempts": len(w),
        "loaded": len(loaded),
        "loaded_passed": sum(map(_passed, loaded)),
        "agent_cost": f"{sum(r.get('costUsd') or 0 for rs in case['arms'].values() for r in rs):.4f}",
        "judge_cost": f"{sum(r.get('judgeCostUsd') or 0 for rs in case['arms'].values() for r in rs):.4f}",
    }
    row["with_low"], row["with_high"] = wilson(wp, len(w))
    if w and target:
        row["verdict"] = "met" if wp >= needed(target, len(w)) else "missed"
    if wo:
        row["without_passed"], row["without_attempts"] = wop, len(wo)
        row["without_low"], row["without_high"] = wilson(wop, len(wo))
        row["ceiling"] = "yes" if wop == len(wo) else "no"
        if w:
            row["gap"] = f"{wp / len(w) - wop / len(wo):+.2f}"
    return row


def _verdict(row: dict) -> str:
    """met or missed against the row's current target, or "" when unmeasured."""
    if not row.get("with_attempts") or not row.get("target"):
        return ""
    met = int(row["with_passed"]) >= needed(int(row["target"]), int(row["with_attempts"]))
    return "met" if met else "missed"


def _shipped_report(path, report: dict) -> None:
    """Refuse a report that is not a with-without run of the shipped cases:
    a single-arm screen has no baseline, and a variant reuses shipped names."""
    if report["suite"].get("ablation") != "with-without":
        raise SystemExit(f"{path}: not a with-without run; screens stay out of cases.csv")
    root = pathlib.Path(report["suite"].get("root", "."))
    for case in report["cases"]:
        if (root / case["dir"]).parent.name != "evals":
            raise SystemExit(f"{path}: {case['name']} ran from {case['dir']}, not evals/")


def update(paths: list, commit: str) -> None:
    meta = metadata()
    rows = {n: {**read().get(n, {}), **m} for n, m in meta.items()}
    for row in rows.values():
        if row.get("verdict"):
            row["verdict"] = _verdict(row)  # the priority, so the target, may have changed
    for path in paths:
        report = json.loads(pathlib.Path(path).read_text())
        if report.get("partial"):
            raise SystemExit(f"{path}: partial run, not a result")
        _shipped_report(path, report)
        for case in report["cases"]:
            if any(_errors(rs) for rs in case["arms"].values()):
                raise SystemExit(f"{path}: {case['name']} has an errored attempt")
            if case["name"] not in rows:
                continue  # a variant or removed case; the CSV holds shipped cases only
            row = rows[case["name"]]
            for c in RESULT:
                row.pop(c, None)
            row.update(result(case, report, commit, int(row["target"] or 0)))
    write(rows)
    print(f"cases.csv: {len(rows)} rows")


def check() -> list:
    meta, rows = metadata(), read()
    problems = [f"{n}: no row in cases.csv" for n in sorted(set(meta) - set(rows))]
    problems += [f"{n}: row names no generated case" for n in sorted(set(rows) - set(meta))]
    for name in sorted(set(meta) & set(rows)):
        for col, want in meta[name].items():
            if rows[name].get(col, "") != want:
                problems.append(f"{name}: {col} is {rows[name].get(col)!r}, generated {want!r}")
    return problems


def suite_rate(cases: list, weights: list, draws: int = 10000, seed: int = 0) -> tuple:
    """Weighted mean of per-case pass rates, with a 95% percentile bootstrap
    that resamples cases and keeps each drawn case's observed rate. Returns
    percentages. A Beta prior per case is not used: at three attempts it pulls
    every case toward 50% and puts the interval below the observed rate."""
    rng = random.Random(seed)
    rates = [p / n for p, n in cases]
    mean = sum(w * r for r, w in zip(rates, weights)) / sum(weights)
    samples = []
    for _ in range(draws):
        picks = [rng.randrange(len(cases)) for _ in cases]
        samples.append(sum(weights[i] * rates[i] for i in picks) / sum(weights[i] for i in picks))
    samples.sort()
    return 100 * mean, 100 * samples[int(0.025 * draws)], 100 * samples[int(0.975 * draws) - 1]


def stats(group: str = None, model: str = "claude-sonnet-5-5") -> None:
    rows = [r for r in read().values() if r.get("with_attempts") and r["agent_model"] == model]
    if group == "rules":
        rows = [r for r in rows if r["case"].startswith("rules-")]
    elif group == "skill":
        rows = [r for r in rows if not r["case"].startswith("rules-")]
    if not rows:
        raise SystemExit("no measured rows")
    judges = {r["judge_model"] for r in rows}
    if len(judges) > 1:
        raise SystemExit(f"rows mix judge models: {sorted(judges)}")
    dates = sorted({r["run_date"] for r in rows})
    print(f"{len(rows)} cases, agent {model}, judge {judges.pop()}, runs {dates[0]} to {dates[-1]}")
    cases = [(int(r["with_passed"]), int(r["with_attempts"])) for r in rows]
    plain = suite_rate(cases, [1] * len(cases))
    weighted = suite_rate(cases, [int(r["weight"]) for r in rows])
    print(f"pass rate (with plugin): {plain[0]:.0f}% [{plain[1]:.0f}-{plain[2]:.0f}]")
    print(f"weighted pass rate (critical 4, high 3, medium 2, low 1): "
          f"{weighted[0]:.0f}% [{weighted[1]:.0f}-{weighted[2]:.0f}]")
    for priority in TARGETS:
        mine = [r for r in rows if r["priority"] == priority]
        if mine:
            met = sum(r["verdict"] == "met" for r in mine)
            print(f"  {priority:<8} target {TARGETS[priority]}%: {met} of {len(mine)} cases met")
    print("loading per expected skill (should-fire and exception cases):")
    skills = {}
    for r in rows:
        if r["kind"] != "should-not-fire":
            s = skills.setdefault(r["expected_skill"], [0, 0])
            s[0] += int(r["loaded"])
            s[1] += int(r["with_attempts"])
    for skill, (k, n) in sorted(skills.items()):
        lo, hi = wilson(k, n)
        print(f"  {skill:<24} {k}/{n} [{lo}-{hi}]{'' if 100 * k >= 80 * n else '  below 80%'}")


def main(argv: list) -> None:
    if not argv or argv[0] not in ("update", "check", "stats"):
        raise SystemExit(__doc__)
    if argv[0] == "update":
        if "--commit" not in argv:
            if len(argv) > 1:
                raise SystemExit("update needs --commit <sha>: the commit the run measured")
            update([], "")
            return
        i = argv.index("--commit")
        update(argv[1:i] + argv[i + 2:], argv[i + 1])
    elif argv[0] == "check":
        problems = check()
        for p in problems:
            print(p)
        if problems:
            raise SystemExit(f"cases.csv: {len(problems)} problem(s); run `cases_csv.py update`")
        print("cases.csv: OK")
    else:
        group = argv[argv.index("--group") + 1] if "--group" in argv else None
        model = argv[argv.index("--model") + 1] if "--model" in argv else "claude-sonnet-5-5"
        stats(group, model)


if __name__ == "__main__":
    main(sys.argv[1:])
