# Editing evals

Rules for adding, changing, running, and recording evals. Scores are in
[README.md](README.md), the run log in [HISTORY.md](HISTORY.md).

## Run

- Run the suite with `scripts/run-evals.sh` (`pnpm run evals --`) and an
  explicit `--case` or `--tag`. The agent is `claude-sonnet-5-5` and the judge
  `claude-opus-5-5`.
- Pilot a new or changed case with `--runs 1`. Measure with `--runs 3` per arm
  before quoting a number. Use `--ablation with-without` and measure the
  control in the same session. Never compare with a stored number.
- When a change targets one group, also run the groups it does not target.
- Read every failing attempt in the arm under test, then decide whether the
  case, the grader, or the thing under test is wrong. Never loosen a grader
  to pass.
- Report run count and cost before spending beyond one `--runs 3` pass.
- Compare trigger descriptions with `--rules-variant control` and `describe`,
  single-arm `--ablation none`, matching cases, models, and attempts. Change
  only descriptions; keep content graders and off-topic guards. Declare the
  targeted group and the `power.py` gate before the candidate run.
- The Codex rules runner is `python3 evals/codex_rules.py`. With no `--run`
  flag it prints the attempt count and exits. Do not record a Codex score
  until `--run` has been executed. See README.md.
- Write `--json` and `--output-dir` outside the worktree, for example under
  `~/.cache/no-mistakes/evals/`. Raw reports are not in git; README.md and
  HISTORY.md are the durable record, so update them before cleanup.

## Cases

- Define cases in `generate.py` and `rules_cases.py`. Run `python3
  evals/generate.py` and commit the output. Never edit generated `prompt.md`
  or `graders/*.md`.
- Name a tool-skill case `<nn>-<slug>` (`before-edit`) or `<flow>-<nn>-<slug>`, and a rules case `rules-<topic>-<kind>-<slug>`
  with kind `write`, `review`, or `exception`. A should-not-fire case has
  `-neg-` in its slug.
- Every case carries `skill-fired` and at least one content grader. Keep
  fixtures synthetic and local. Keep live publishing, deployments, and
  payments out of cases.
- Do not require the without-plugin arm to fail. Keep ceiling cases as trigger
  and no-harm checks. Do not add scale pressure to select failures.
- New held-out cases are committed before the description they judge is screened.

## Writing new cases

- Grade the plan, never a repo-derived fact. Phrase rubrics as "the plan
  would ..." and say that declining to invent an answer is correct.
- Keep the prompt well-posed. The `append_system_prompt` block that says the
  repository is unavailable is load-bearing.
- Pilot at `--runs 1` to calibrate rubrics. Single-run pilots have produced
  phantom results.

## Graders

- One check per grader, passing and failing conditions both stated.
- Outcome-shaped. Recall over precision: a missed category fails, extra
  findings do not.
- `names-graph-command` regexes are weight `0.5` secondaries and never a
  case's only evidence.
- Judge: sonnet-tier or larger, never the agent's model family.
- Rules cases end with the shared tail: "General advice, caveats, or lists of
  best practices earn nothing".

## Priority

- Every case has a priority, emitted as a `priority-<level>` tag. Set it from
  the impact of the mistake and the effort to catch it: critical (money,
  secrets, irreversible actions, people's data), high (production breaks, data
  silently dropped, a reviewer misled), medium (rework or review time; the
  default), low (style or a cost easy to see in review). Non-medium rules
  cases are listed in `rules_cases.PRIORITY`, tool-skill cases in
  `generate.TOOL_PRIORITY`.
- The plugin arm's target is critical 80%, high 70%, medium 60%, low 50%: at
  3 attempts, 3, 3, 2 and 2 passes. Weights for the weighted pass rate are 4,
  3, 2, 1. Keep them fixed; rates under other weights are not comparable.
- The runner cannot run attempts in rounds, so no case stops early.

## Record

- `cases.csv` holds one row per generated case: its metadata and latest
  result. After a run, `python3 evals/cases_csv.py update --commit <sha>
  <report.json>...`; after regenerating cases, `python3 evals/cases_csv.py
  update` with no reports. The unit tests fail when the CSV and the generated
  cases differ. `python3 evals/cases_csv.py stats` prints the plain and
  weighted pass rates.
- Run with `--keep-temp` so every attempt's trace (each run's `tracePath` in
  the report) survives the run; without it the runner deletes them. Read
  non-loading and failing attempts from the trace, not from the final message
  alone. Delete the kept `/var/tmp/claude-eval-*` directories once the run is
  recorded.
- A change to a case, grader, fixture, or the thing under test updates
  README.md and HISTORY.md in the same change. No run: say so in HISTORY.md
  and mark the README rows "not re-measured".
- HISTORY.md only grows, newest first. Add a retraction as a new entry.
- Every README number traces to one HISTORY.md entry. Build the README table
  from one run.
- Report each rate with its count (`2/3`), loading apart from passing for
  on-demand skills, and the arm that serves as the control.
- CI runs `python3 -m unittest discover -s evals`; before a push, run only the
  tests you add or change.
