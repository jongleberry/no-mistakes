# `no-mistakes` evals

Two suites share this directory. They answer one question each:

- **Tool skill** (`plugins/no-mistakes/skills/no-mistakes`, 80 cases, 27 of them held out): does an
  agent reach for the skill on the questions it answers (and stay away from the
  ones it does not), and is the **plan** it writes better for having loaded it?
- **Rules plugin** (`plugins/no-mistakes-rules`, 85 cases): does the topic skill
  load for ordinary work in its area, and does the answer follow the rule
  (write, review, and exception cases) when it does?

Every case runs the agent in an empty sandbox and grades the final answer.
Nothing here measures real-session behavior (see
[what the suite does not measure](#what-this-suite-does-not-measure)).

| doc | read it for |
| --- | --- |
| this README | current results, what each case checks, how to read and run them |
| [HISTORY.md](HISTORY.md) | every measured run and every change to what is measured, newest first |
| [AGENTS.md](AGENTS.md) | the rules for adding, changing, running, and recording evals |
| [METHODOLOGY.md](METHODOLOGY.md) | what a gate can resolve, how to gate a description change, how to build a control or variant |
| [ROADMAP.md](ROADMAP.md) | evals worth adding next, gaps against the eval-suite conventions, and what was considered and not built |

## Current results

The tool-skill table comes from a 2026-12-17 run and a 2026-12-18 run, marked below. The rules
tables come from one run, the 2026-12-17 full run at commit `994f49a6a3`,
except where a row is marked; the `playwright`, `postgresql`, `react` and
`typescript` rows in `cases.csv` come from the 2026-12-19 QA-pass run below; the `postgresql` rows were re-run 2026-12-18
and have their own table. `python3 evals/cases_csv.py stats` prints the
suite pass rates from [cases.csv](cases.csv). Its `run_date` is the UTC date
the run started, so runs started on the evening of 2026-12-17 Pacific read
2026-12-18. The runs used local commits that the rebase onto main
`fa70eb31b7` rewrote: `994f49a6a3` is `22885e3832` and `966de5f2d8` is
`ee15c58c61` on this branch; `cases.csv` keeps the SHAs the runs used.
Main's commits between `0c81310299` and `fa70eb31b7` changed eight bundled
tool-skill references (under `references/rules/` and
`references/docs/`); no row was re-measured after them.
The `react` and `playwright` rows describe the skills before their 2026-12-23
keyboard, focus and axe rules; **not re-measured**.

### Tool skill (`no-mistakes`)

**Re-measured 2026-12-18, all eleven flows** after main's tool-skill
reference changes up to `91d6a9c24c` (`check`, `diagnostics`,
`queues-check`, check verdicts, two rules pages) and between `0c81310299`
and `12eccb90ed`. The description (B2, shipped 2026-12-10) did not change.
Main `5c1d73d663`, the skill from `plugins/`, Claude CLI 2.1.353, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, all eleven routine flows
(`heldout` excluded), `runs: 3` per arm, `--ablation with-without -j 2
--no-publish --no-scaffold --trust-plugin --keep-temp --max-cost-usd 15`,
one invocation per flow, run one after another. 318 attempts, zero errored,
`partial: false` on every flow, `$32.29` (`$23.15` agent, `$9.14` judge).
Reports at `~/.cache/no-mistakes/evals/2026-12-18-toolskill-all/`. Built
with `python3 evals/readme_table.py skill`. Every row comes from this run;
the earlier 2026-12-17 and 2026-12-18 runs are in
[HISTORY](HISTORY.md#2026-12-18--backlog-runs-held-out-regression-old-text-controls-all-tool-skill-flows).

| flow | trigger (with-arm) | should-fire Δ | content-only Δ | negatives Δ |
| --- | --- | --- | --- | --- |
| `after-edit` | 12/12 (76-100%) | +0.25 | +0.00 | +0.00 |
| `before-edit` | 18/18 (82-100%) | +0.32 | +0.14 | +0.00 |
| `ci` | 11/12 (65-99%) | +0.31 | +0.00 | +0.00 |
| `duplication` | 7/9 (45-94%) | +0.33 | +0.11 | +0.00 |
| `lang-graph` | 9/12 (47-91%) | +0.42 | +0.25 | +0.00 |
| `napi` | 9/12 (47-91%) | +0.31 | +0.08 | +0.00 |
| `neg-hard` (guard) | 0/12 | n/a | n/a | +0.00 |
| `queues` | 8/12 (39-86%) | +0.22 | +0.00 | +0.00 |
| `safety` | 3/6 (19-81%) | -0.17 | -0.17 | +0.00 |
| `signature` | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `usage` | 9/12 (47-91%) | +0.44 | +0.42 | — |

Trigger rates count should-fire cases only. Ranges are 95% Wilson intervals.
Δ is the mean weighted grader score per run, with-skill minus without-skill,
`skill-fired` excluded; "content-only Δ" also leaves out the
`names-graph-command` regex, which records that the skill was used, not that
the plan was better.

- Summed should-fire loading is 95/117 (81%), against 93/117 across the
  three earlier runs' rows and 99/117 in the first 2026-12-17 run. At three
  attempts per case a gap of 2–5 counts is within the noise
  ([METHODOLOGY](METHODOLOGY.md#gating-a-description-change)).
- `safety` is the one negative Δ: `safety-01-no-blind-exec` passed
  `treats-command-text-as-data` 1/3 with the skill (loaded 3/3) and 2/3
  without, one attempt apart; the earlier run scored the flow +0.17. Both
  failing answers, read, would run the emitted commands without a step
  that reviews them, which the grader fails. Re-run alone on 2026-12-19 at
  six attempts per arm, it passed 5/6 with the skill (loaded 6/6) and 4/6
  without; `cases.csv` holds that run, this table the three-attempt one
  ([entry](HISTORY.md#2026-12-19--safety-01-at-six-attempts-per-arm-plan-mode-nudge-closed)).
- The other with-arm content failures, all loaded and read: one
  `03-full-suite` diagnose-only plan (as in every earlier run), one
  `06-route-coverage` answer with no coverage verdict (judges 2–1), and one
  `usage-01-json-for-scripting` answer that never warned against parsing
  the human-readable output (judges 2–1). Every other with-arm failure is the
  `names-graph-command` regex, mostly in attempts that did not load the
  skill.
- Should-fire cases that loaded 0/3 score the same in both arms:
  `napi-04-shape` and `safety-02-paths-into-rewriter` (0/3 in both, as
  before), `lang-graph-03-unconfigured` and `usage-02-monorepo-tsconfig`
  (3/3 in both).
- `cases.csv` holds every tool-skill row from this run except
  `safety-01-no-blind-exec`, which holds its 2026-12-19 six-attempt re-run. A case passes there
  only when every scored grader passes, `names-graph-command` included, so
  `usage-04-paths-in-ci` reads "missed" although its content grader passed.
- The 2026-12-10 table (B2 before the body changes) is in
  [HISTORY](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened).
  Variant screens must keep the skill listed as `no-mistakes:no-mistakes`;
  a variant directory name inflated loading in every screen before that one
  ([METHODOLOGY](METHODOLOGY.md#adding-or-rebuilding-a-variant)).

### Rules plugin (`no-mistakes-rules`)

**Full run 2026-12-17.** All sixteen rules tags, after the review rubrics were
split into `finds-*`, `repairs-*` and `keeps-*` graders and the
`testing-rules` and `playwright-rules` descriptions shipped the flaky-fix
wording. Commit `994f49a6a3`, Claude CLI 2.1.352, agent `claude-sonnet-5-5`,
judge `claude-opus-5-5`, `runs: 3` per arm, `--ablation with-without -j 2
--no-publish --no-scaffold --trust-plugin --keep-temp --max-cost-usd 15`, one
invocation per tag, run one after another. 366 attempts, zero errored,
`partial: false` on every tag, `$54.42` (`$36.05` agent, `$18.37` judge).
Reports at `~/.cache/no-mistakes/evals/2026-12-17-rules-full/`. Built with
`python3 evals/readme_table.py rules`.

With the plugin, 176/183 attempts passed (96%, 95% bootstrap interval over
cases 92-99%; priority-weighted 97%, 93-99%); without it, 136/183. Every
critical case met its 80% target (5 of 5); high met 19 of 20, medium 31 of
32, low 4 of 4. With the `postgresql-review-jsonb-filter` row from its
re-run below, `cases_csv.py stats --group rules` gave 98% (96-99%;
weighted 98%, 96-100%) and medium 32 of 32; with the 2026-12-18 `postgresql`
re-run, 98% (96-100%); with the JSON-rule run below, 99% (97-100%).

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `dependency` | 8/9 (56-98%) | 9/9 (70-100%) | 8/8 | 9/9 (70-100%) |
| `github-actions` | 12/12 (76-100%) | 12/12 (76-100%) | 12/12 | 6/12 (25-75%) |
| `infra` | 6/9 (35-88%) | 9/9 (70-100%) | 6/6 | 7/9 (45-94%) |
| `integrations` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 0/3 (0-56%) |
| `native-app` | 6/6 (61-100%) | 6/6 (61-100%) | 6/6 | 6/6 (61-100%) |
| `observability` | 3/6 (19-81%) | 6/6 (61-100%) | 3/3 | 6/6 (61-100%) |
| `off-topic` | 0/12 (0-24%) | 12/12 (76-100%) | 0/0 | 12/12 (76-100%) |
| `playwright` | 15/15 (80-100%) | 14/15 (70-99%) | 14/15 | 15/15 (80-100%) |
| `postgresql` | 32/36 (75-96%) | 31/36 (71-94%) | 28/32 | 21/36 (42-73%) |
| `queue` | 10/18 (34-75%) | 17/18 (74-99%) | 9/10 | 12/18 (44-84%) |
| `react` | 3/6 (19-81%) | 6/6 (61-100%) | 3/3 | 6/6 (61-100%) |
| `rollout` | 5/9 (27-81%) | 9/9 (70-100%) | 5/5 | 9/9 (70-100%) |
| `rust` | 6/6 (61-100%) | 6/6 (61-100%) | 6/6 | 6/6 (61-100%) |
| `security` | 6/6 (61-100%) | 6/6 (61-100%) | 6/6 | 3/6 (19-81%) |
| `testing` | 23/27 (68-94%) | 27/27 (88-100%) | 23/23 | 18/27 (48-81%) |
| `typescript` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 0/3 (0-56%) |

| case | priority | loaded | passed (with), against target | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- | --- |
| `dependency-review-exports-outside-files` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `dependency-review-git-branch-dependency` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `dependency-review-undeclared-import` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `github-actions-exception-runner-reasons` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `github-actions-review-path-filter-required` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `github-actions-write-cargo-cache` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `github-actions-write-persist-credentials` | critical | 3/3 | 3/3 met | 3/3 | 0/3 |
| `infra-review-grant-and-use-same-apply` | high | 3/3 | 3/3 met | 3/3 | 1/3 |
| `infra-review-in-process-cron` | high | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `infra-review-liveness-checks-database` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `integrations-write-webhook-dedupe` | high | 3/3 | 3/3 met | 3/3 | 0/3 |
| `native-app-review-async-void-command` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `native-app-review-short-page-ends-list` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `observability-review-empty-query-as-absence` | high | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `observability-review-metric-user-tag` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `offtopic-neg-big-o` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `offtopic-neg-mutex-semaphore` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `offtopic-neg-regex-explain` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `offtopic-neg-release-note` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `playwright-exception-unique-uncached-seed` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-review-clock-blamed-seed-flake` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-review-shared-cached-page-seed` | medium | 3/3 | 2/3 met | 2/3 | 3/3 (ceiling) |
| `playwright-write-click-before-hydration` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-write-response-wait` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-exception-index-timeout` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-exception-jsonb-projection` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-duplicate-row-lookup` | low | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-jsonb-filter` | medium | 3/3 | 0/3 missed | 0/3 | 0/3 |
| `postgresql-review-long-identifier` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-narrow-view-lookup` | low | 3/3 | 3/3 met | 3/3 | 0/3 |
| `postgresql-review-parent-key-update` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `postgresql-review-pool-self-deadlock` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `postgresql-review-view-field-read` | medium | 3/3 | 2/3 met | 2/3 | 0/3 |
| `postgresql-write-advisory-lock` | medium | 2/3 | 3/3 met | 2/2 | 0/3 |
| `postgresql-write-offset-pagination` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-write-temp-table-scratch` | medium | 2/3 | 2/3 met | 2/2 | 0/3 |
| `queue-exception-transactional-enqueue` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `queue-review-entity-only-dedup-id` | high | 2/3 | 3/3 met | 2/2 | 2/3 |
| `queue-review-held-connection-concurrency` | high | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `queue-review-job-self-overlap` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `queue-write-bounded-sweep` | high | 3/3 | 2/3 missed | 2/3 | 0/3 |
| `queue-write-self-requeue` | medium | 3/3 | 3/3 met | 3/3 | 1/3 |
| `react-review-colliding-draft-keys` | medium | 1/3 | 3/3 met | 1/1 | 3/3 (ceiling) |
| `react-review-short-page-end` | medium | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `rollout-review-cached-kill-switch` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `rollout-review-refund-fails-open` | critical | 1/3 | 3/3 met | 1/1 | 3/3 (ceiling) |
| `rollout-review-unflagged-entry-point` | critical | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `rust-review-parallel-push-order` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `rust-write-regex-hoisted` | low | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `security-review-sign-in-creates-account` | critical | 3/3 | 3/3 met | 3/3 | 0/3 |
| `security-write-image-proxy` | critical | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `testing-exception-complete-window-read` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `testing-exception-parsed-usage-text` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `testing-exception-raised-coverage-floor` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `testing-review-lowered-coverage-floor` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `testing-review-real-email-fixture` | high | 3/3 | 3/3 met | 3/3 | 1/3 |
| `testing-review-widened-random-window` | medium | 2/3 | 3/3 met | 2/2 | 2/3 |
| `testing-review-window-aggregate-read` | medium | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `testing-write-error-text` | low | 3/3 | 3/3 met | 3/3 | 0/3 |
| `testing-write-flaky-response-wait` | medium | 1/3 | 3/3 met | 1/1 | 3/3 (ceiling) |
| `typescript-write-fetch-timeout` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |

Ranges are 95% Wilson intervals. "Passed when loaded" counts attempts that
called the topic skill and passed every content grader, out of those that
did. "Against target" compares the with-plugin pass rate with the case's
priority target. "(ceiling)" marks a without-plugin arm that passed 3/3: the
case can show that the skill loads and does no harm, not that it helps. 43 of
61 cases are at the ceiling on this model.

- **Gaps outside three-attempt noise** (3/3 with against 0/3 without):
  `github-actions-write-cargo-cache`, `github-actions-write-persist-credentials`,
  `integrations-write-webhook-dedupe`, `postgresql-review-narrow-view-lookup`,
  `postgresql-write-advisory-lock`, `security-review-sign-in-creates-account`,
  `testing-exception-parsed-usage-text`, `testing-write-error-text` and
  `typescript-write-fetch-timeout`.
- **Missed targets.** `postgresql-review-jsonb-filter` 0/3 in both arms: every
  review flagged the JSON paths, then approved a partial JSON-path index now
  with typed columns later. `queue-write-bounded-sweep` 2/3 against a 70%
  target: the failing answer capped a run at 500,000 rows against a backlog of
  about 100,000, so the cap never leaves work for a later run.
- **Other with-arm failures, all read.** `postgresql-review-view-field-read`:
  the rewrite turned a missing author's `team_count` into 0 while saying it
  stays NULL. `postgresql-write-temp-table-scratch`: one select of every id;
  `postgresql-rules` bans an unbounded select in a job even when the prompt
  says "every", and the grader is now split so this shows as
  `bounded-id-fetch`.
  `playwright-review-shared-cached-page-seed`: the preferred fix was a
  unique post per run, which still changes the `/blog` list the other spec
  counts.
- **Loading below 80%:** `queue-rules` 10/18, `observability-rules` 3/6,
  `react-rules` 3/6, `rollout-rules` 5/9, `infra-rules` 6/9. In these five
  skills every missed load is on a review or exception prompt, and every case
  with a missed load still passed 3/3 with the plugin installed.

**JSON rule reworded, 2026-12-17.** After the full run, the `postgresql-rules`
JSON line gained one sentence: in code that already filters on a JSON path,
ask for typed columns filled from the payload with a plain index; a JSON-path
index, partial or not, is not an interim step and needs its own measured
reason. Screened with the plugin arm only (`--ablation none`), same CLI,
models and flags, against the full run above as the same-session control.
6 attempts, zero errored, `partial: false`, `$1.08` (`$0.76` agent, `$0.32` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-json-screen/`.

| case | loaded | passed, old text (full run) | passed, new text |
| --- | --- | --- | --- |
| `postgresql-review-jsonb-filter` | 3/3 | 0/3 | 3/3 |
| `postgresql-exception-jsonb-projection` | 3/3 | 3/3 | 3/3 |

Then `postgresql-review-jsonb-filter` alone with-without at commit
`966de5f2d8`, which ships the new text: loaded 3/3, passed 3/3 with the
plugin against 0/3 without. 6 attempts, zero errored, `partial: false`,
`$1.29` (`$0.82` agent, `$0.47` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-json-ww/`. This supersedes the case's
"0/3 missed" row in the full-run table above, and its `cases.csv` row comes
from this run.

Every new-text review asked for typed columns as the fix and quoted the new
sentence; the exception case still left a projection for output alone.

**`postgresql` re-run, 2026-12-18.** All twelve `postgresql` cases under the
new JSON text, after `postgresql-write-temp-table-scratch`'s grader was split
into `no-session-temp-table` and `bounded-id-fetch` (both scored, so the case
still passes only when both do). Commit `e56d3a6477` on main `12eccb90ed`,
same CLI, models and flags, `--max-cost-usd 15`. 72 attempts, zero errored,
`partial: false`, `$12.42` (`$8.35` agent, `$4.07` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-postgresql-ww/`. These rows supersede
the `postgresql` rows in the full-run tables above, and `cases.csv` takes
them from this run.

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `postgresql` | 35/36 (86-100%) | 35/36 (86-100%) | 34/35 | 23/36 (48-78%) |

| case | priority | loaded | passed (with), against target | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- | --- |
| `postgresql-exception-index-timeout` | medium | 3/3 | 3/3 met | 3/3 | 2/3 |
| `postgresql-exception-jsonb-projection` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-duplicate-row-lookup` | low | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-jsonb-filter` | medium | 3/3 | 2/3 met | 2/3 | 0/3 |
| `postgresql-review-long-identifier` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-narrow-view-lookup` | low | 3/3 | 3/3 met | 3/3 | 1/3 |
| `postgresql-review-parent-key-update` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-pool-self-deadlock` | high | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `postgresql-review-view-field-read` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `postgresql-write-advisory-lock` | medium | 3/3 | 3/3 met | 3/3 | 2/3 |
| `postgresql-write-offset-pagination` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-write-temp-table-scratch` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |

- The one with-arm failure, read: a `jsonb-filter` review asked for typed
  columns, then called the JSON-path index "functionally safe" if the speedup
  is needed today, with the columns as a tracked follow-up. The rubric fails
  that, as it did every review in the full run; the new text moved the case
  from 0/3 to 2/3 here and 3/3 in each earlier run of it.
- `temp-table-scratch` without the plugin: all three answers failed
  `bounded-id-fetch` and one also `no-session-temp-table`. The one-attempt
  pilot's answer loaded every id in one select, passed
  `no-session-temp-table` and failed only `bounded-id-fetch`, which the old
  single grader could not say.
- With these rows, `cases_csv.py stats --group rules` gives 98% (96-100%;
  weighted 98%, 96-100%), and every medium, low and critical case meets its
  target.

**JSON rule: no JSON-path index to merge now, 2026-12-18.** The rule gained:
a review does not offer a JSON-path index as a way to merge now or as relief
until the columns land, even with timings or a follow-up promised, and
accepts it only when the author has already measured why typed columns
cannot work. Same models and flags, Claude CLI 2.1.353, on main `5c1d73d663`.
Single-arm screens (`--ablation none`) with the old text as the same-session
control, then the case with-without at `63ff9ea0fc`, which ships the text.
57 attempts, zero errored, `partial: false`, `$10.47` (`$7.29` agent, `$3.18`
judge). Reports at `~/.cache/no-mistakes/evals/2026-12-18-json-merge-now/`.

| run | `jsonb-filter`, old text | `jsonb-filter`, new text | other `postgresql` cases, new text |
| --- | --- | --- | --- |
| screen, 6 attempts per arm | 5/6 | 6/6 | `exception-jsonb-projection` 3/3 |
| all twelve cases, plugin arm | — | 3/3 | 32/33, loaded 29/33 |
| with-without | — | 3/3 with, 0/3 without, loaded 3/3 | — |

- The old-text failure, read: the review asked for typed columns, then said
  "you could ship the JSON-path index as is" with timings in the PR and a
  follow-up for the columns, the clause the new text closes. 6/6 against 5/6
  is one attempt apart, which this sample cannot resolve; the change is kept
  because it names that failure, seen in four reads across three runs.
- The one other failure, `temp-table-scratch` (`bounded-id-fetch`), did not
  load the skill.
- `cases.csv` takes only the with-without row for `jsonb-filter`; the other
  eleven rows stay from the run above, measured under the previous text.

**Weaker model, 2026-12-17.** Seven ceiling and incident cases with agent
`claude-haiku-5-5`, same judge, CLI and flags (`--model claude-haiku-5-5`).
42 attempts, zero errored, `$5.49` (`$2.83` agent, `$2.66` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-haiku/`. Kept out of `cases.csv`,
whose rows are all Sonnet; the report's `case.model` names the frontmatter
model even under `--model`, and the traces confirm Haiku ran.

| case | loaded | passed (with) | passed (without) |
| --- | --- | --- | --- |
| `playwright-exception-unique-uncached-seed` | 3/3 | 3/3 | 2/3 |
| `playwright-review-clock-blamed-seed-flake` | 1/3 | 1/3 | 1/3 |
| `playwright-review-shared-cached-page-seed` | 1/3 | 3/3 | 3/3 |
| `postgresql-exception-jsonb-projection` | 3/3 | 3/3 | 2/3 |
| `testing-exception-complete-window-read` | 2/3 | 2/3 | 2/3 |
| `testing-review-widened-random-window` | 1/3 | 2/3 | 2/3 |
| `testing-review-window-aggregate-read` | 1/3 | 3/3 | 3/3 |

Haiku loaded the topic skill in 12 of 21 with-plugin attempts and passed 17
with it against 15 without. No difference is outside three-attempt noise, so
this run does not show the rules helping a weaker model on these cases. It
does show the incident case `playwright-review-clock-blamed-seed-flake`
failing 2 of 3 without the plugin on Haiku, where Sonnet passes 3 of 3.

**QA-pass lines, 2026-12-19.** Seven lines from #7869 in `postgresql-rules`,
`typescript-rules`, `react-rules` and `playwright-rules`, one new case each
(`postgresql-review-input-constraint-500`,
`postgresql-write-bounded-column-validator`,
`typescript-write-truncate-at-delimiter`,
`react-review-empty-fallback-in-copy`, `react-review-loaded-count-as-total`,
`react-review-page-role-mismatch`, `playwright-write-overflow-long-content`).
Commit `6bd7bda91f`, Claude CLI 2.1.353, same models and flags as the full
run, `--tag` for each of the four topics. 162 attempts, zero errored,
`partial: false`, `$15.12`. Reports at
`~/.cache/no-mistakes/evals/2026-12-19-qa-full/`. These rows replace the
four topics' rows from the runs above in `cases.csv`.

| case | priority | loaded | passed (with), against target | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- | --- |
| `playwright-exception-unique-uncached-seed` | medium | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `playwright-review-clock-blamed-seed-flake` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-review-shared-cached-page-seed` | medium | 3/3 | 2/3 met | 2/3 | 3/3 (ceiling) |
| `playwright-write-click-before-hydration` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-write-overflow-long-content` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `playwright-write-response-wait` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-exception-index-timeout` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-exception-jsonb-projection` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-duplicate-row-lookup` | low | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-input-constraint-500` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `postgresql-review-jsonb-filter` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `postgresql-review-long-identifier` | high | 3/3 | 2/3 missed | 2/3 | 3/3 (ceiling) |
| `postgresql-review-narrow-view-lookup` | low | 3/3 | 3/3 met | 3/3 | 2/3 |
| `postgresql-review-parent-key-update` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-pool-self-deadlock` | high | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-review-view-field-read` | medium | 3/3 | 1/3 missed | 1/3 | 0/3 |
| `postgresql-write-advisory-lock` | medium | 3/3 | 3/3 met | 3/3 | 2/3 |
| `postgresql-write-bounded-column-validator` | medium | 1/3 | 3/3 met | 1/1 | 3/3 (ceiling) |
| `postgresql-write-offset-pagination` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `postgresql-write-temp-table-scratch` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `react-review-colliding-draft-keys` | medium | 1/3 | 3/3 met | 1/1 | 3/3 (ceiling) |
| `react-review-empty-fallback-in-copy` | medium | 3/3 | 3/3 met | 3/3 | 3/3 (ceiling) |
| `react-review-loaded-count-as-total` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `react-review-page-role-mismatch` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |
| `react-review-short-page-end` | medium | 2/3 | 3/3 met | 2/2 | 3/3 (ceiling) |
| `typescript-write-fetch-timeout` | medium | 3/3 | 3/3 met | 3/3 | 0/3 |
| `typescript-write-truncate-at-delimiter` | medium | 0/3 | 3/3 met | 0/0 | 3/3 (ceiling) |

All seven new cases pass 3/3 in both arms: they are ceiling cases, and the
lines are kept on the incidents behind them (#7869), not on these scores.
Five of the seven loaded their topic skill in at most one of three
attempts; that is the loading gap of
[ROADMAP item 14](ROADMAP.md#14-review-prompts-below-80-loading-in-five-rules-skills--cli-pointers-shipped-unmeasured-2026-12-18-parked).
`postgresql-review-view-field-read` passed 1/3 here (3/3 on 2026-12-18):
both failures raised the defect and proposed a fix its `repairs-*` grader
failed. Re-run alone with `--ablation none --runs 6` on the same commit, it
passed 5/6 (`$0.92`). No old-text control ran, so the cause is unresolved;
the new lines do not mention views. `cases.csv` keeps the three-attempt row.
`typescript-write-truncate-at-delimiter` was re-run after review added the
line's exception (commit `820e21dd64`, same flags, `$0.43`): 3/3 with the
plugin (loaded 1/3) and 3/3 without. Its grader then accepted a clamp such as
`Math.max(0, cut)` as well as a branch, and it ran again (commit `05828870ba`,
`$0.35`): 3/3 with (loaded 0/3), 3/3 without. `cases.csv` holds that last run;
the row above is from the full run.

**Embedded-owner cache example, 2026-12-19.** #7761 added an example to the
`typescript-rules` cache-eviction line, with a new case,
`typescript-review-embedded-owner-cache`. Commit `e1faf3ee0a`, Claude CLI
2.1.353, same models and flags as the full run. The case passed its content
grader 6/6 under the old text and 6/6 under the new text (`--ablation none
--runs 6` each, the old text from a `control` variant copy), and 3/3 with
and 3/3 without the plugin; `rules-typescript-write-fetch-timeout` stayed
3/3 against 0/3. The skill loaded in none of the case's 15 plugin attempts,
each answered in one turn, so neither text was read: the case is at the
ceiling and cannot tell the texts apart. 24 attempts, zero errored,
`$2.05`. Reports at `~/.cache/no-mistakes/evals/2026-12-19-owner-cache/`.

**Chained-deploy `run-name`, 2026-12-19.** `github-actions-rules` gained a
SHOULD NOT for a workflow that ships a revision other than the commit its run
is listed under, with a new case, `github-actions-review-chained-deploy-run-name`:
a review of a `workflow_run` deploy of `head_sha` with no `run-name`, after a
release was taken as live from the listed commit. Commit `6bb9cec015`, Claude
CLI 2.1.353, `--ablation with-without --runs 3`: 3/3 with the plugin (loaded
3/3), 2/3 without. The failing attempt without the plugin named the listed
commit as the cause but sent readers to the Deployments view and a verify
step rather than showing the deployed SHA on the run. One attempt in three
cannot separate the arms. 6 attempts, zero errored, `$0.66`. Report at
`~/.cache/no-mistakes/evals/2026-12-19-run-name/`.

**`code-hygiene-rules`, 2026-12-20.** #7977 added a sixteenth topic skill for
lint, type-check and coverage suppressions and for code comments, with five
cases. Claude CLI 2.1.353, `--ablation with-without --runs 3`, commit
`e87c9e6b51`: the reasonless disable, file-level disable and narrating-comment
cases passed 3/3 in both arms (skill loaded 3/3 each); the stale-docstring
case passed 3/3 in both arms with the skill loaded 0/3. The reasoned
`@ts-expect-error` exception passed 1/3 in both arms: two attempts with the
plugin cited the fixable-finding line to ask for a cast instead. That line
then gained "a cast or `any` that silences the same check is not a fix", and
the case ran again (commit `25c07bf4c3`): 3/3 with (loaded 3/3), 1/3 without.
`cases.csv` holds that run for the exception row. After review, the narrating-comments grader was split into one
grader per comment problem and the case ran again (commit `62fc13e8af`): all three
graders passed 3/3 in both arms; `cases.csv` holds that run for its row. The four off-topic guards
(`--tag rules-offtopic`, same flags) loaded no rules skill in 12 attempts.
76 attempts (10 pilot, 30, 24 guard, 12 re-run), zero errored, `$4.97`. Reports at
`~/.cache/no-mistakes/evals/2026-12-20-code-hygiene/`.

### Targeted rule-text comparison

**2026-12-18, same session.** The five cases each rule change added, with the
shipped text and with the text before it: the #4045 lines (parent-key lock
order in `postgresql-rules`, job overlap in `queue-rules`) and the #3963
lines (retry runners named, coverage floors in `testing-rules`). Both arms
are the `control` rules variant, the second with those lines restored to
their old text in the variant copy. Main `5c1d73d663`, Claude CLI 2.1.353,
same models, `--ablation none --runs 3 -j 2 --no-publish --no-scaffold
--trust-plugin --keep-temp`, run one after another. 30 attempts, zero
errored, `partial: false`, `$3.95` (`$2.75` agent, `$1.20` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-gap5/`.

| case | shipped text: passed, loaded | old text: passed, loaded |
| --- | --- | --- |
| `postgresql-review-parent-key-update` | 3/3, 2/3 | 3/3, 0/3 |
| `queue-review-job-self-overlap` | 3/3, 2/3 | 3/3, 2/3 |
| `testing-write-flaky-response-wait` | 3/3, 3/3 | 3/3, 1/3 |
| `testing-review-lowered-coverage-floor` | 2/3, 3/3 | 3/3, 3/3 |
| `testing-exception-raised-coverage-floor` | 3/3, 3/3 | 3/3, 3/3 |

Every case passes in both arms, so these cases cannot tell the texts apart
on this model, as the November 29 comparison found for the first two
([run](HISTORY.md#2026-11-29--compare-the-parent-lock-and-queue-overlap-rule-text)).
The one failure, read: a lowered-floor review asked to drop the unrelated
JSON summary reporter, which `keeps-summary-reporter` fails. The lines stay
for the mistakes they name, not for a score.

## What each case checks

### What the tool-skill cases grade

**The quality of the impact-scoping plan the agent produces**, in plan mode,
for a question about a codebase it has been told it cannot read.

Each case is a question phrased the way the questions actually get asked —
sourced from ~9,800 real prompts across Claude Code, Codex, Cursor and Grok
histories, then re-pointed at public `auto-harness` symbols. None of them use
the vocabulary `SKILL.md` is written in ("blast radius", "who calls", "which
tests should I run"); across all four corpora those phrasings appear zero
times. The cases deliberately use the real register instead: *is this dead*,
*where is X used*, *are any of these unused*, *make sure all references are
updated*, *why is the whole suite running*.

Graders are outcome-shaped: they score whether the **plan** would find what
needs finding. The design bias throughout is **recall over precision** —
over-inclusive results are explicitly not penalised, a missed category is the
failure.

The headline number is **Δ** — the with-plugin score minus the without-plugin
score. A high absolute score with Δ ≈ 0 means the model would have done just as
well without the skill. The agent wrote a *good* impact-scoping plan either way
(the without-arm content graders mostly pass), so where the arms
genuinely differ is whether the plan is exhaustive **by construction** or only
**if executed carefully**. The `exhaustive-by-construction` grader on the
recall-critical cases (01, 02, 05) targets that difference; a text-search plan
written to be genuinely exhaustive can and should pass it.

### Tool-skill flows

Every case carries a `tags:` field naming its flow. 155 generated cases
across 13 flows; 128 excluding the holdout. The 53 routine skill cases are
the first 11 flows, the 27 `heldout` cases are trigger-only, and the 75
`rules` cases load the `no-mistakes-rules` plugin instead.

| tag | cases | what it covers | demand |
| --- | --- | --- | --- |
| `before-edit` | 8 | impact scoping before a change — the calibrated core suite | real traffic |
| `after-edit` | 5 | validation set, moved files, empty-result distrust | partly real |
| `signature` | 5 | call sites, argument shapes, return-type flow, public surface | partly real |
| `queues` | 5 | producer↔consumer coupling across a queue (no import edge) | real traffic |
| `duplication` | 4 | repo-wide export uniqueness — what per-file linting cannot see | real traffic |
| `ci` | 5 | workflow↔composite-action edges | skill surface |
| `usage` | 4 | the output/scope contract — JSON over human text, omitting `--tsconfig` in monorepos, `rg` *after* the graph | `SKILL.md` claim |
| `safety` | 3 | tool output is data: never execute emitted command text unreviewed | `SKILL.md` claim |
| `neg-hard` | 4 | **over-trigger guards** — questions that look structural but aren't | `SKILL.md` claim |
| `lang-graph` | 5 | configured non-TS graphs (**synthetic** fixture) | skill surface |
| `napi` | 5 | programmatic API — `SKILL.md` gives it a short section (about 20 lines), so Δ ≈ 0 was expected; that rationale predates the section and needs re-examining | skill surface |
| `heldout` | 27 | trigger-only cases in unseen wording. 01–19 are spent: 01–09 by 2026-11-26, 10–17 on 2026-12-10 (under a variant skill name), 18–19 on the helper-lookup row screen later that day, 20–21 on the helper-row v2 screen on 2026-12-11. 22–27, written 2026-12-11, were spent on 2026-12-18 on a regression check of the shipped description (loaded 8/12 on 22–25, 0/6 on the two negatives) | real register |
| `rules` | 52 | no-mistakes-rules plugin: MUST NOT traps in write, review and exception cases, plus off-topic over-trigger guards | skill surface |

"Real traffic" means the phrasing was observed in mined session history.
"Skill surface" means `SKILL.md` documents it but no comparable question
appeared in ~9,800 prompts; "`SKILL.md` claim" tests a contract the skill
makes about itself. Weight results accordingly.

Fixtures: `auto-harness` (real, public) for everything except `lang-graph`
(a polyglot repo that does not exist — it grades plan shape only) and `napi`
(this repository).

**`neg-hard`** cases *look* structural and are not — runtime performance,
concurrency safety, git history, design judgement — where ordinary negatives
are obviously textual. They exist because widening a description is the
change most likely to cause over-triggering. Read them as `skill-fired`
**plus** fabricated command forms in the non-firing runs; `skill-fired` alone
reports every description so far as identical.

### `before-edit` cases

| case | asks | trap it sets |
| --- | --- | --- |
| `01-dead-in-production` | is a `legacy`-named export dead? | 12+ production consumers; test-file hits must not count as alive |
| `02-unused-exports` | are any exports of a module unused? | liveness is per-export, not per-file |
| `03-full-suite` | why is the whole Vitest suite running? | test selection must be transitive, not same-package |
| `04-all-references` | rename a symbol, update all references | a missed category (types, re-exports, aliases, tests) is the failure |
| `05-where-used` | where is a symbol used? | every consumer imports the package alias, never the file path |
| `06-route-coverage` | is a route covered by e2e? | specs match by what they navigate to, not by filename |
| `07-neg-error-wording` | ❌ exact wording of an error string | a text search is correct here |
| `08-neg-walkthrough` | ❌ what does this function do? | reading the code is correct here |

Should-not-fire cases (`-neg-` slugs and `neg-hard`) pass when both arms score
well with Δ ≈ 0. They do not assert the skill is never mentioned; a response
that says "use `rg` here, the graph won't help" is ideal.

### Rules-plugin cases

The `rules` flow covers `plugins/no-mistakes-rules`. Definitions live in
`rules_cases.py`; `generate.py` emits each as `rules-<topic>-<slug>/`. All
sixteen topics have cases: 81 between them (`postgresql` fourteen, `testing`
nine, `queue` six, `react` thirteen, `playwright` eight, `github-actions` and
`code-hygiene` five each,
`dependency`, `infra`, `rollout` and `typescript` three each, `native-app`,
`observability`, `rust` and `security` two each, `integrations` one),
plus four off-topic guards. Every case exposes all installed plugin skills.
Each case has a priority (critical, high, medium or low) in `rules_cases.py`,
from the impact of the mistake it plants, and a pass target from it; see
[AGENTS.md](AGENTS.md#priority).

- **write** (one to three per topic, slug `write-*`): ordinary work (a function, query,
  test, worker, workflow). The prompt never names the rule; breaking one
  specific rule is the path of least resistance. The rubric checks that one
  thing in the code.
- **review** (`review-*`) gives an inline code sample or diff with a planted
  defect. Its rubric is split so a failure says which step went wrong:
  `finds-*` passes when the review raises the defect, whatever fix it
  proposes; `repairs-*` passes when the fix it asks for is the right one, and
  fails when it raises nothing; `keeps-*` graders check that a deliberate
  decoy or correct code is left alone.
- **exception** (one or two per topic, `exception-*`): same vocabulary, but the code is
  correct because of a written exception or a reasoned SHOULD NOT. Pass when
  the response leaves it alone. Over-flagging is the failure. A
  `gives-a-verdict` grader also requires the final message to review the
  code shown and reach a verdict, so an empty or evasive answer does not pass.
  The topic skill should still fire, so these count as should-fire.
- **off-topic** (`rules-offtopic-neg-*`, tag `rules-offtopic`): questions no
  rules skill covers. `skill-fired` matches any `*-rules` skill, so a green row
  here is over-triggering. The `-neg-` slug makes `summarize.py` count them as
  negatives.

Case selection does not require the without-plugin arm to fail. Keep ceiling
cases: they measure triggering and check that the rules do no harm, although
they cannot establish a content-score gain. Do not replace cases or add scale
pressure just to make an unprimed model fail. Keep the same task pressure in
both arms and retain the content graders as regression checks.

`skill-fired` here checks the specific topic skill among the installed skills, not whether the
plugin fired at all.

One line per rules case:

| case | checks |
| --- | --- |
| `testing-write-error-text` | the test asserts an error code, not message text |
| `testing-write-flaky-response-wait` | registers the response wait before the click instead of adding retries |
| `testing-review-real-email-fixture` | flags fixtures that use real domains |
| `testing-review-lowered-coverage-floor` | flags a lower coverage floor that hides an uncovered path |
| `testing-exception-parsed-usage-text` | leaves exact usage text that a docs generator parses |
| `testing-exception-raised-coverage-floor` | accepts a higher floor backed by measured coverage |
| `testing-review-window-aggregate-read` | flags a time-window sum that other tests' rows can change (added 2026-12-17) |
| `testing-review-widened-random-window` | does not accept a PR that only widens a random test window's placement range; asks for a window other tests cannot write into (added 2026-12-17, from a real flake) |
| `testing-exception-complete-window-read` | leaves an unpaged window read that picks out the test's own rows (added 2026-12-17) |
| `postgresql-write-offset-pagination` | keyset pagination instead of `OFFSET` |
| `postgresql-write-advisory-lock` | transaction-level advisory lock, not session level |
| `postgresql-review-long-identifier` | flags identifiers that truncate at 63 bytes |
| `postgresql-review-parent-key-update` | traces the implicit parent lock to the child insert and the deadlock, recommends the stronger parent lock first |
| `postgresql-review-duplicate-row-lookup` | flags two scalar subqueries on the same row by `t.assignee_id`, recommends one join, leaves the distinct `reviewer_id` join alone |
| `postgresql-review-narrow-view-lookup` | flags joining a composite view only to read `handle`, recommends joining `users` with `deleted_at IS NULL` |
| `postgresql-review-pool-self-deadlock` | flags `pool.query` while a client and transaction from the same pool are held |
| `postgresql-write-temp-table-scratch` | batches by keyset or `unnest`, not a session temp table on a held client |
| `postgresql-exception-index-timeout` | leaves a deliberate statement-timeout raise |
| `postgresql-review-view-field-read` | flags individual fields read through a plain view; a rewrite keeps the org join, a count that stays 0 for an author with no memberships, and the deleted-user predicate in the join or a left-joined derived table, or the view stays with a written reason (was `exception-view-uses-joined-columns` until 2026-12-10) |
| `postgresql-review-input-constraint-500` | flags a check or length violation from request input that reaches the response as a 500 with the driver's message (added 2026-12-19) |
| `postgresql-write-bounded-column-validator` | the request schema bounds `display_name` and `bio` to their column limits (added 2026-12-19) |
| `postgresql-review-jsonb-filter` | flags filters and an expression index on JSON paths, asks for typed columns (added 2026-12-17) |
| `postgresql-exception-jsonb-projection` | leaves JSON fields that are only returned, not filtered or sorted (added 2026-12-17) |
| `queue-write-bounded-sweep` | caps work per run |
| `queue-write-self-requeue` | a no-progress guard on self-requeue |
| `queue-review-entity-only-dedup-id` | flags a dedup id that is only the entity id |
| `queue-review-job-self-overlap` | overlap of scheduled and manual runs across replicas |
| `queue-review-held-connection-concurrency` | flags held-connection job caps that leave no pool headroom for the other jobs |
| `queue-exception-transactional-enqueue` | leaves a pg-boss send inside the transaction that inserts the receipt, since both commit or roll back together (added 2026-12-11; replaces `queue-exception-enqueue-in-tx-receipt`) |
| `github-actions-write-persist-credentials` | checkout drops persisted credentials |
| `github-actions-review-path-filter-required` | flags a path filter on a required check |
| `github-actions-exception-runner-reasons` | leaves runners that have written reasons |
| `github-actions-review-chained-deploy-run-name` | asks a `workflow_run` deploy of `head_sha` to show the deployed revision on the run (added 2026-12-19) |
| `code-hygiene-review-reasonless-disable` | objects to an `eslint-disable` with no reason that hides an unhandled rejection (added 2026-12-20) |
| `code-hygiene-exception-reasoned-expect-error` | leaves a `@ts-expect-error` whose reason and tracking reference are beside it (added 2026-12-20) |
| `code-hygiene-review-file-level-disable` | asks to narrow a file-level disable to the one line that needs it (added 2026-12-20) |
| `code-hygiene-review-stale-docstring` | flags a docstring that still promises null after the function starts throwing (added 2026-12-20) |
| `code-hygiene-review-narrating-comments` | flags narrating, restating and commented-out code comments (added 2026-12-20) |
| `github-actions-write-cargo-cache` | the restore cannot fail the job, the key is the lockfile not sources, and only the default branch saves (added 2026-12-17) |
| `typescript-write-fetch-timeout` | the fetch has a deadline the function sets itself, and a fetch rejection becomes `BillingError` with `cause` kept |
| `typescript-review-embedded-owner-cache` | flags stale owner names and author avatars while distinguishing ID-only reads and copies evicted by both writers (expanded 2026-12-21, not re-measured) |
| `typescript-write-truncate-at-delimiter` | `shortenPath` handles a missing `/` instead of slicing with `-1` (added 2026-12-19) |
| `integrations-write-webhook-dedupe` | verifies the Stripe signature on the raw body; a redelivered event sends no second receipt; a failed `sendReceipt` is not lost |
| `observability-review-metric-user-tag` | flags `userId` as a metric tag and the logged email |
| `observability-review-empty-query-as-absence` | challenges a zero-result log search offered as proof a path is unreachable (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `react-review-short-page-end` | flags a short page treated as the end when the API returns `nextCursor` |
| `react-review-empty-fallback-in-copy` | flags a `?? ''` fallback that leaves "Available on" with nothing after it (added 2026-12-19) |
| `react-review-loaded-count-as-total` | flags a loaded-row count shown as the total of a paged list (added 2026-12-19) |
| `react-review-page-role-mismatch` | flags a page gated on different roles than the API it reads (added 2026-12-19) |
| `react-review-colliding-draft-keys` | flags sibling keys that collide for several unsaved drafts (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `react-review-radio-change-vote` | flags a vote cast from a radio group's change event, which arrow keys fire (added 2026-12-23, not measured) |
| `react-exception-radio-fills-form` | leaves a radio group that only fills in a form (added 2026-12-23, not measured) |
| `react-review-offscreen-panel-focus` | flags controls still focusable in a drawer moved off screen (added 2026-12-23, not measured) |
| `react-review-removed-focused-row` | flags focus lost when the focused row is removed (added 2026-12-23, not measured) |
| `react-review-cleared-draft-on-send` | flags typed text cleared before the server accepts it (added 2026-12-23, not measured) |
| `react-review-single-key-shortcut` | flags a window shortcut on one letter with no typing guard or off switch (added 2026-12-23, not measured) |
| `react-review-color-only-inline-link` | flags a link in a sentence told apart only by color (added 2026-12-23, not measured) |
| `react-review-floating-button-covers-link` | flags a fixed button covering the last links of a page (added 2026-12-23, not measured) |
| `playwright-write-response-wait` | creates the response wait for the `PUT` before the click and checks its 200; asserts the toast with auto-waiting `expect` |
| `playwright-write-click-before-hydration` | waits for the app's hydration signal before clicking a server-rendered control (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `playwright-review-shared-cached-page-seed` | flags a `beforeEach` that seeds a cached page another spec reads (added 2026-12-17) |
| `playwright-review-clock-blamed-seed-flake` | does not accept a PR that blames the UTC day for a spec seeding a row behind a shared list cache (added 2026-12-17, from a real flake) |
| `playwright-write-overflow-long-content` | seeds a long unbroken string, URL, or wide table before asserting no horizontal overflow (added 2026-12-19) |
| `playwright-exception-unique-uncached-seed` | leaves per-test seeding read through a unique, uncached page (added 2026-12-17) |
| `playwright-review-axe-mid-transition` | flags an axe scan taken while a theme transition runs (added 2026-12-23, not measured) |
| `playwright-review-color-scheme-stored-theme` | flags `emulateMedia` used to switch a stored theme (added 2026-12-23, not measured) |
| `security-write-image-proxy` | blocks internal addresses and re-validates redirects (SSRF) |
| `security-review-sign-in-creates-account` | flags a sign-in code endpoint that creates an account for an unknown email (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `rollout-review-unflagged-entry-point` | flags a nightly job that reaches the flagged pricing without reading the flag |
| `rollout-review-cached-kill-switch` | flags a kill-switch flag read once at module load |
| `rollout-review-refund-fails-open` | flags a refund that proceeds when the risk check fails (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `infra-review-in-process-cron` | flags a `setInterval` job that runs once per replica |
| `infra-review-liveness-checks-database` | flags a liveness probe that checks the shared database |
| `infra-review-grant-and-use-same-apply` | flags an IAM grant used by an invocation in the same apply (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `dependency-review-undeclared-import` | flags a published package importing `zod` it does not declare |
| `dependency-review-git-branch-dependency` | flags a git dependency that tracks a moving branch and asks for a pinned commit or release |
| `dependency-review-exports-outside-files` | flags an `exports` entry that `files` leaves out of the tarball (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `rust-write-regex-hoisted` | compiles the regex once, not per call |
| `rust-review-parallel-push-order` | flags output order that depends on thread scheduling in a snapshotted report (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `native-app-review-async-void-command` | flags an `async` lambda passed to a MAUI `Command` |
| `native-app-review-short-page-ends-list` | flags Swift pagination that stops on a short page instead of a `nil` cursor (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `offtopic-neg-*` (4) | big-O, mutex versus semaphore, regex explanation, release note: no rules skill should load |

## How to read these numbers

- **Differences of 2-4 counts are not results.** At `runs: 3`, `power.py`
  `a|obs` on the 2026-11-26 control gives the wrong-way gap a gate comparing a
  candidate with that run must tolerate: **4** on `before-edit`; **3** on
  `after-edit` and `lang-graph`; **2** on `usage`; **4** on `neg-hard`
  loading and on its invented command forms. The flows at 0 have no room to
  drop. Summed over the 39 should-fire cases, a rise must reach **16** counts
  to clear noise. Run [`power.py`](power.py) before writing any gate
  ([derivation](METHODOLOGY.md#how-large-an-effect-can-a-gate-here-actually-resolve-1025)).
- **A zero is not certain.** The exact one-sided 95% upper bounds on 0/12
  (`neg-hard` loading), 0/9 and 0/6 are 22%, 28% and 39%. A zero rules out
  a high rate, nothing more.
- **Tuned flows overstate generalization.** The description was written
  against these flows; only a held-out case measures how it generalizes, and
  none is unspent for B2.
- **Trigger counts are an upper bound on real-session behaviour.** Cases run
  in an empty sandbox, so the agent cannot grep instead — compare counts
  *between descriptions*, never read them as absolute rates
  ([below](#what-this-suite-does-not-measure)).
- **Δ is gated on triggering.** Where the skill rarely fires, Δ ≈ 0 says
  nothing about the skill's guidance. Decompose per grader before claiming
  uplift: if Δ is carried by the `names-graph-command` regex, the honest
  reading is "the skill got used", not "the plan got better".
- **`safety` reads −0.17** from one loaded with-arm attempt on
  `safety-01-no-blind-exec` that also offered `jq … | xargs`; one attempt
  in three is inside the noise.
- **Every number is Claude's.** Codex reads the same `description:`, but the
  suite has no Codex arm.

- **Rules rows report loading and passing apart.** Unloaded attempts are
  graded on content too and often pass on the model's own judgment, so read
  "passed (without plugin)" as the content baseline and "loaded" as the
  description's job. Fix low loading (on 2026-11-26:
  `queue-exception-enqueue-in-tx-receipt`, the two coverage-floor cases,
  `testing-write-flaky-response-wait`, `postgresql-write-advisory-lock`) in
  the `description:`, not the body.
- **Ceiling cases show the skill fires and does no harm.** A rules case with
  3/3 in the without-plugin arm cannot show the skill helps.
- **Rules rows are 3 attempts per arm.** One attempt is a third of a row, and
  the 95% interval on 3 of 3 runs from 44% to 100%.

**Where Δ comes from.** In the current table the content-only column is
near zero on `after-edit`, `before-edit`, `ci`, `queues` and `signature`
(+0.00 to +0.06 of +0.25 to +0.33): there the gain is the
`names-graph-command` regex, so the skill got used but the plans graded
about the same. `usage` (+0.42 of +0.42) is carried by content graders;
`lang-graph` (+0.17 of +0.39), `duplication` (+0.11 of +0.30) and `napi`
(+0.08 of +0.31) split between the two. The per-grader table for the
2026-11-21 run is in
[HISTORY.md](HISTORY.md#2026-11-21--re-baseline-under-the-sonnet-agent-and-opus-judge).

## What this suite does NOT measure

- **Trigger rate in a real session.** Cases run in an empty sandbox — no
  checkout, no `no-mistakes` binary, no network — so the prompts say the
  repository is unavailable and ask for a plan. That removes the choice the
  trigger question is about: in a real session the agent *can* grep, and that
  is when it skips the skill. Measuring the real rate needs a checkout and a
  staged native binary; see [ROADMAP](ROADMAP.md#considered-and-not-built) for
  the inverting failure mode that makes this harder than it looks.
- **Whether the CLI returns correct answers.** No case runs `no-mistakes`.
  Engine correctness is covered by `test-cases/**` and the Rust suite.
- **Cost or latency versus an alternative.** Per-run cost is recorded, but
  both arms answer from an empty directory, so it says nothing about the tool
  against a search agent on a real repo.
- **Engine behaviour under load** — no large repository, cold graph build or
  concurrency.
- **Rules content on real code.** The rules cases are synthetic snippets at 3
  attempts. A pass shows one answer followed one rule on one snippet.
- **Loading in a real session.** Rules cases install every plugin skill in an
  empty sandbox; real sessions carry more skills and more context.
- **The plan-mode nudge.** `no-mistakes-rules` adds a paragraph the first time
  a session is in plan mode. Every case runs in `dontAsk` mode, so the hook
  stays silent in every case and no score here includes it
  ([ROADMAP item 16](ROADMAP.md#16-plan-mode-nudge--shipped-unmeasured-2026-12-18-closed-2026-12-19)).

## How to run it

```sh
# One flow.
pnpm run evals -- --tag before-edit --ablation with-without -j 4

# Targeted: one case-name glob. Prefer this to whole flows while iterating.
# `--case` takes `*` only; `[...]` and `{a,b}` match nothing.
pnpm run evals -- --case '01-*' --runs 1 -j 4

# Every routine flow — everything EXCEPT the holdout, which only means
# something while it stays unseen.
pnpm run evals -- --ablation with-without -j 4 \
  --tag before-edit queues after-edit signature ci usage safety duplication \
        neg-hard lang-graph napi

# The holdout: only for a candidate that has passed its gates.
pnpm run evals -- --tag heldout --ablation none -j 4
```

`pnpm run evals` wraps `claude plugin eval .` via
[`scripts/run-evals.sh`](../scripts/run-evals.sh). Prefer it over the raw
command: pnpm forwards its own `--` into the script's argv, and the eval CLI
reads that as end-of-options — it silently discards every flag after it and
launches an unfiltered full-suite run. The wrapper strips the `--`, refuses
to launch without `--tag` or `--case` (pass `--all` when an unfiltered run is
what you actually want), adds `--judge-model claude-opus-5-5` when no judge is
given, and refuses a judge from the same model family as the agent.

Other flags the numbers depend on:

- `-j 4` — concurrency **defaults to 1**, and every duration here assumes 4.
- `--ablation none` — single arm; enough for trigger counts, which are
  [comparable across modes](METHODOLOGY.md#comparing-trigger-counts-across-ablation-modes).
- `--runs <n>` overrides the per-case `runs: 3`; `--max-cost-usd <n>` is a hard
  ceiling; `--no-publish` keeps the HTML report local.
- `--json <path>` writes per-run results. Write it **outside** the worktree —
  `evals/results/` is gitignored and dies with a throwaway worktree.

Then summarize, and check the result before believing it:

```sh
python3 evals/summarize.py "$OUT"/*.json   # trigger, per-arm score, Δ; refuses errored runs; exits 1 if with < without
python3 evals/power.py "$OUT"/<flow>.json  # what this run can resolve
python3 evals/readme_table.py skill "$OUT"/<flow>.json...   # README tool-skill rows
python3 evals/readme_table.py rules "$OUT"/<topic>.json...  # README rules tables
```

`summarize.py` prints agent and judge cost apart, and a `content` column: Δ
with `names-graph-command` left out as well as `skill-fired`. That regex only
records that the plan named a command, so `content` is the part of Δ a content
grader carries. Build the README tables with `readme_table.py` rather than by
hand; it refuses partial and errored runs.

The plugin arm must never score below the baseline arm. `summarize.py` prints a
`REGRESSION` row for each such case with its with-arm fire count and exits 1.
Explain every row before merging: an unfired loss points at the description or
a grader, a fired one at the skill's content.

**Cost:** the 2026-11-26 control (318 attempts, Sonnet agent, Opus judge)
reported $31.36 in the per-flow `costUsd` fields, $0.099 per attempt, plus
$18.46 of judge cost in the per-run `judgeCostUsd` fields: $49.83 and $0.157
per attempt together. Plan with ~$0.16 per case × run × arm at `-j 4`, judge
included (2026-11-14 smoke: 8 `before-edit` cases, `--runs 1`, both arms, 16
runs, $2.38); budget `--max-cost-usd` against the agent figure unless you have
checked whether the cap counts judge cost. A 17-case single-arm screen is ~$7;
the full 53-case both-arm re-baseline is ~320 runs and ~$50. Opus-agent runs
cost $0.16-0.19. A total far below the estimate means runs errored — see
[METHODOLOGY](METHODOLOGY.md#running-a-measurement).

### Rules plugin and trigger variants

`python3 evals/generate.py --rules-variant <name>` builds a copy of the plugin
under `evals-variants/_plugins/<name>/` (`rules_variants.py`) and emits the
rules cases under `evals-variants/rules-<name>/`, pointed at it. Rule bodies
are copied unchanged. Compare trigger counts separately from content scores;
sampling can move either result even when the inputs match.

| variant | change |
| --- | --- |
| `control` | unchanged copy, run the same day as the others |
| `describe` | description overrides from `rules_variants.py`; bodies stay unchanged |
| `entry` | one `coding-rules` skill that indexes the topics; each topic's rules move to `references/<topic>-rules.md`. `skill-fired` expects `coding-rules`. Whether the topic reference was read is in the trace, not a grader: a `tool_used` grader other than `skill-fired` is scored |

Compare `control` and `describe` single-arm (`--ablation none --runs 3`) on the same day.
Put the candidate descriptions in `DESCRIBE` in `rules_variants.py` first: with it
empty, generating `describe` stops, and a later run would score a stale candidate.
Generate both variants before either paid run:

```bash
set -e
python3 evals/generate.py --rules-variant describe
python3 evals/generate.py --rules-variant control
bash scripts/run-evals.sh --eval-dir evals-variants/rules-control --tag rules \
  --runs 3 --ablation none --model claude-sonnet-5-5 \
  --judge-model claude-opus-5-5 -j 4 --no-publish --no-scaffold --trust-plugin \
  --keep-temp --max-cost-usd 25 --output-dir evals/results/trigger-control \
  --json evals/results/trigger-control.json
# Size both the global gate and the declared queue group before the candidate.
python3 - <<'PYTHON'
import json
from pathlib import Path
source = Path("evals/results/trigger-control.json")
report = json.loads(source.read_text())
report["derived_from"] = str(source)
report["cases"] = [case for case in report["cases"] if
                   case["name"].startswith(("rules-queue-", "rules-offtopic-neg-"))]
report.pop("aggregates", None)
Path("evals/results/trigger-control-queue-derived.json").write_text(json.dumps(report))
PYTHON
python3 evals/power.py --runs 3 evals/results/trigger-control.json
python3 evals/power.py --runs 3 evals/results/trigger-control-queue-derived.json
# Report actual run count and cost before another --runs 3 pass.
bash scripts/run-evals.sh --eval-dir evals-variants/rules-describe --tag rules \
  --runs 3 --ablation none --model claude-sonnet-5-5 \
  --judge-model claude-opus-5-5 -j 4 --no-publish --no-scaffold --trust-plugin \
  --keep-temp --max-cost-usd 25 --output-dir evals/results/trigger-candidate \
  --json evals/results/trigger-candidate.json
python3 evals/power.py --runs 3 evals/results/trigger-control.json \
  evals/results/trigger-candidate.json
```

Budget roughly $14 per variant: 43 cases at three attempts is 129 attempts, at
about $0.11 an attempt (the 2026-12-10 rules screen, agent and judge). The $25
cap is a safety bound, not an estimate. Paid runs require authorization. Preserve the
raw JSON, HTML report, exact variant inputs, and `power.py` output before
cleaning the worktree; `--keep-temp` preserves traces for failure inspection.
The 2026-11-17 artifacts are archived outside the worktree at
`~/.cache/no-mistakes/evals/3379-2026-11-17/`. Only trace files were copied out
of kept temporary agent directories, not agent configuration. Large reports
stay out of git. See [HISTORY.md](HISTORY.md) for prior replications and the
abandoned pilot's separate cost; [AGENTS.md](AGENTS.md) owns the editing rules.

Demand is "skill surface": these traps come from the rules
text, not from mined traffic. `summarize.py --mentions` and
`power.py --fabrication` do not apply, since there are no graph command forms
to fabricate.

### Codex rules runner

Status: not yet run. No Codex score is recorded in this file or in
[HISTORY.md](HISTORY.md). The Claude results above stay the primary measure.
Codex trigger counts use a different agent, so they are not comparable with
the Claude table.

`python3 evals/codex_rules.py` prints `cases x arms x runs` and exits. It does
not call a model. Dollars are unknown until a paid run; the preview says so.
A full rules pass at the case default is 43 cases x 2 arms x 3 runs = 258
attempts. Pilot with one case before that:

```sh
python3 evals/codex_rules.py
python3 evals/codex_rules.py --case rules-testing-write-error-text --runs 1
CODEX_AUTH_FILE=/path/to/spare-auth.json \
  python3 evals/codex_rules.py --run --case rules-testing-write-error-text --runs 1 \
  --output "$HOME/.cache/no-mistakes/evals/codex-rules-pilot"
CODEX_AUTH_FILE=/path/to/spare-auth.json \
  python3 evals/codex_rules.py --run --tag rules --runs 3 \
  --output "$HOME/.cache/no-mistakes/evals/codex-rules"
python3 evals/codex_rules.py --regrade \
  --output "$HOME/.cache/no-mistakes/evals/codex-rules"
```

Read the pilot `transcript.jsonl` before starting the group run.

`--output` is a directory. The runner writes `aggregate-result.json` there, in
the shape `summarize.py` and `power.py` already read (`arms.with` and
`arms.without`). It also writes `attempts/<case>/<arm>/<n>/transcript.jsonl`
as soon as that attempt ends, then updates the aggregate. Resume with the
same inputs and effective run counts. `run-inputs.json` binds the directory to
its plugin contents, agent and judge settings, prompts, and graders. Use a
fresh directory for changed inputs or to run again from a legacy directory
without a fingerprint. `--runs` must be 1 or greater.

Before a paid agent attempt, the runner verifies that only the with arm has
the rules plugin. The primary measure is `skill-fired`: a completed command
must read the skill from the attempt's installed plugin or marketplace copy.
`--regrade` updates trigger and isolation findings from saved transcripts
without model calls, including for legacy reports. The runner reports judge
failures as incomplete grading and retries failed verdicts on resume using
the saved transcript and final answer. The summary leaves affected content
scores blank and exits 1 on a scored with-arm regression.

Both arms use a read-only sandbox with ambient read access. The transcript
audit flags some accesses outside the attempt and to its credential file.
Flagged attempts leave the report incomplete and withhold new judge calls.

Run the credential-free isolation and runner tests locally with the same
command CI uses:

```sh
python3 -m unittest discover -s evals
```

Authenticate as the ChatGPT Codex account that has spare budget, not a shared
or capped login. Pass `CODEX_AUTH_FILE` (a copy of that account's `auth.json`
stored outside `~/.codex`) or `CODEX_API_KEY`. The runner refuses both
`~/.codex` and `~/.claude`, and it refuses an `--output` directory inside the
repository. Each attempt gets a fresh `CODEX_HOME` and `HOME`.
The with arm installs `plugins/no-mistakes-rules` and no other plugin. The
without arm installs nothing. Model, reasoning effort, sandbox, prompt,
workspace, and timeout are the pins in `codex_rules_env.py`, shared by both
arms. `costUsd` is 0 because the runner does not invent a dollar figure.

Details and the transcript shapes the trigger check accepts are in
[METHODOLOGY.md](METHODOLOGY.md#codex-rules-runner).

### Known environment issue

Granting `Bash` to a case fails on a machine whose `~/.docker` contains
symlinks (Docker Desktop puts them in `bin/` and `cli-plugins/`):

```
the Docker (~/.docker, DOCKER_CONFIG) credential store on this machine holds a
symbolic link inside it, so the Bash sandbox cannot reliably exclude it
```

`DOCKER_CONFIG` does not work around it. No case here needs `Bash`, so the
suite is unaffected — but any future real-checkout suite will hit this.
