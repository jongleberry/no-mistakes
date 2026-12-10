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
"""
import pathlib
import shutil

# Only the skills a screen changes. Every other skill keeps its shipped
# description, so `describe` differs from `control` in these lines alone.
# 2026-12-10: say "writing or reviewing" for the two topics that loaded 0/3 on
# review prompts.
DESCRIBE = {
    "dependency-rules": "Load before writing or reviewing a change that adds, upgrades, or removes a dependency, or edits package.json, a lockfile (pnpm-lock.yaml, package-lock.json), a Dependabot config, or an npm publish step. Lists the defects to avoid and the patterns that need a stated reason.",
    "rollout-rules": "Load before writing or reviewing a feature flag, a change to an API, event, or message contract, a deploy that spans services, a new table, service, or write path that needs an entry point, or code that touches payments, refunds, or other irreversible actions. Lists the defects to avoid and the patterns that need a stated reason: flags, deploy order, compatibility, unreachable new code, irreversible actions, string-referenced config.",
}

ENTRY_DESCRIPTION = "Load before writing, reviewing, or fixing code, tests, SQL, migrations, CI workflows, background jobs, infrastructure, or dependencies. Indexes the defects to avoid by topic: tests, PostgreSQL, queues and scheduled jobs, GitHub Actions, TypeScript and Node, React and Next.js, security, third-party APIs, rollout, observability, infra, dependencies, Rust, native apps, and Playwright."

ENTRY_SKILL = "coding-rules"
VARIANTS = ("control", "describe", "entry")


def _split(text: str) -> tuple[str, str]:
    _, front, body = text.split("---\n", 2)
    return front, body


def _description(front: str) -> str:
    for line in front.splitlines():
        if line.startswith("description: "):
            return line.removeprefix("description: ").strip('"')
    raise ValueError("no description")


def build(name: str, src: pathlib.Path, out: pathlib.Path) -> str | None:
    """Write variant `name` of the plugin at `src` to `out`. Returns the skill
    every should-fire case expects, or None when each case expects its topic."""
    if name not in VARIANTS:
        raise SystemExit(f"unknown rules variant {name!r}; one of {', '.join(VARIANTS)}")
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
