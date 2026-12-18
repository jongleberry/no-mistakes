"""Trigger variants of the no-mistakes-rules plugin, built from plugins/ at run time.

`python3 evals/generate.py --rules-variant <name>` builds the variant plugin under
evals-variants/_plugins/<name>/ and emits the rules and off-topic cases under
evals-variants/rules-<name>/, pointed at it. Rule bodies are copied unchanged;
only descriptions or skill layout differ. Trigger counts and content scores
are reported separately; see README "Rules-plugin cases".

- control: an unchanged copy, so a same-day run shares paths and cost with the
  variants.
- describe: overlay the candidate descriptions in DESCRIBE without changing
  rule bodies. Candidates need not match the shipped descriptions.
- entry: one `coding-rules` skill whose body indexes the topics; each topic's
  rules move to references/<topic>-rules.md.
- nudge: an unchanged copy plus a SessionStart hook whose output tells the
  agent to load the matching skill before writing or reviewing code.
"""
import pathlib
import shutil

# Only the skills a screen changes. Every other skill keeps its shipped
# description, so `describe` differs from `control` in these lines alone.
# Empty between screens: the 2026-12-10 "writing or reviewing" candidates for
# dependency-rules and rollout-rules shipped (HISTORY 2026-12-10, second pass).
# Put the next candidate here before running `describe`.
DESCRIBE: dict[str, str] = {
    # 2026-12-17 (ROADMAP item 12): name reviewing a fix for a flaky or failing
    # test, which the incident cases ask for and load 0/12 under control.
    "testing-rules": "Load before writing, reviewing, or fixing any automated test, test helper, or test runner config such as a coverage threshold, including a pull request that fixes a flaky or failing test even when its cause looks clear (Vitest, Jest, node:test, backend integration tests, React Testing Library, XCTest, xUnit). Lists the test defects to avoid and the patterns that need a stated reason: assertions, mocks, fixtures, isolation, timers, snapshots, coverage. Browser tests also load playwright-rules.",
    "playwright-rules": "Load before writing, reviewing, or de-flaking a Playwright or other browser end-to-end test or its seed data, including a pull request that fixes a flaky end-to-end test even when its cause looks clear, or adding data-testid attributes to UI. Lists the defects to avoid and the patterns that need a stated reason: waits, locators, test ids, setup and seeding, network mocking, timeouts.",
}

ENTRY_DESCRIPTION = "Load before writing, reviewing, or fixing code, tests, SQL, migrations, CI workflows, background jobs, infrastructure, or dependencies. Indexes the defects to avoid by topic: tests, PostgreSQL, queues and scheduled jobs, GitHub Actions, TypeScript and Node, React and Next.js, security, third-party APIs, rollout, observability, infra, dependencies, Rust, native apps, and Playwright."

ENTRY_SKILL = "coding-rules"
VARIANTS = ("control", "describe", "entry", "nudge")

#: Added to the session by the `nudge` variant's SessionStart hook.
NUDGE = (
    "The no-mistakes-rules plugin is installed. Before you write, review, fix, "
    "or de-flake code, tests, SQL, migrations, CI workflows, background jobs, "
    "infrastructure, or dependencies, load each matching *-rules skill with the "
    "Skill tool, even when the task looks clear. Do not load them for questions "
    "that are not about code.\n"
)
NUDGE_HOOKS = (
    '{"hooks": {"SessionStart": [{"hooks": [{"type": "command", '
    '"command": "cat \\"${CLAUDE_PLUGIN_ROOT}/hooks/session-start.txt\\""}]}]}}\n'
)


def _split(text: str) -> tuple[str, str]:
    _, front, body = text.split("---\n", 2)
    return front, body


def _description(front: str) -> str:
    for line in front.splitlines():
        if line.startswith("description: "):
            return line.removeprefix("description: ").strip('"')
    raise ValueError("no description")


def validate(name: str) -> None:
    """Refuse a variant that cannot be built, before anything is deleted."""
    if name not in VARIANTS:
        raise SystemExit(f"unknown rules variant {name!r}; one of {', '.join(VARIANTS)}")
    if name == "describe" and not DESCRIBE:
        raise SystemExit("DESCRIBE is empty: add the candidate descriptions to screen")


def build(name: str, src: pathlib.Path, out: pathlib.Path) -> str | None:
    """Write variant `name` of the plugin at `src` to `out`. Returns the skill
    every should-fire case expects, or None when each case expects its topic."""
    validate(name)
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(src, out)
    skills = out / "skills"
    if name == "describe":
        for skill, desc in DESCRIBE.items():
            path = skills / skill / "SKILL.md"
            front, body = _split(path.read_text())
            old = _description(front)
            path.write_text("---\n" + front.replace(old, desc, 1) + "---\n" + body)
    if name == "nudge":
        (out / "hooks").mkdir()
        (out / "hooks" / "session-start.txt").write_text(NUDGE)
        (out / "hooks" / "hooks.json").write_text(NUDGE_HOOKS)
    if name != "entry":
        return None
    rows, refs = [], {}
    for path in sorted(skills.glob("*/SKILL.md")):
        front, body = _split(path.read_text())
        topic = path.parent.name
        refs[topic] = body.lstrip("\n")
        rows.append(f"| `references/{topic}.md` | {_description(front)} |")
    shutil.rmtree(skills)
    entry = skills / ENTRY_SKILL
    (entry / "references").mkdir(parents=True)
    for topic, body in refs.items():
        (entry / "references" / f"{topic}.md").write_text(body)
    (entry / "SKILL.md").write_text(
        f'---\nname: {ENTRY_SKILL}\ndescription: "{ENTRY_DESCRIPTION}"\n---\n\n'
        "# Coding rules\n\n"
        "Before you write or review, read the reference for every topic the task "
        "touches. MUST NOT is a defect. SHOULD NOT needs a stated, measured reason.\n\n"
        "| Reference | Covers |\n| --- | --- |\n" + "\n".join(rows) + "\n"
    )
    return ENTRY_SKILL
