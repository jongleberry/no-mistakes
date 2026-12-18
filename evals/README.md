# `no-mistakes` evals

Two suites share this directory. They answer one question each:

- **Tool skill** (`plugins/no-mistakes/skills/no-mistakes`, 80 cases, 27 of them held out): does an
  agent reach for the skill on the questions it answers (and stay away from the
  ones it does not), and is the **plan** it writes better for having loaded it?
- **Rules plugin** (`plugins/no-mistakes-rules`, 61 cases): does the topic skill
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

The tool-skill table comes from the 2026-12-17 re-measure after the skill
body changes
([entry](HISTORY.md#2026-12-17--tool-skill-re-measured-two-incident-cases-added-jsonb-rubric-stated)).

The rules tables come from six runs, each topic or case from the last run
that measured it: the third 2026-12-17 run for `postgresql-review-jsonb-filter` and the
second for the two incident cases
([entry](HISTORY.md#2026-12-17--tool-skill-re-measured-two-incident-cases-added-jsonb-rubric-stated));
the first 2026-12-17 run for the rest of `github-actions`, `integrations`,
off-topic, `playwright`, `postgresql` and `testing`
([entry](HISTORY.md#2026-12-17--four-changed-rules-topics-re-measured-seven-cases-added));
the 2026-12-10 grader-correction re-run for `dependency` and `typescript`
([entry](HISTORY.md#2026-12-10--grader-corrections-re-measured-helper-lookup-row-screened-not-shipped));
the 2026-12-10 second pass for `infra` and `rollout`
([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened));
and the 2026-12-10 first pass for the rest
([entry](HISTORY.md#2026-12-10--both-suites-re-measured-eleven-rules-topics-and-eight-held-out-cases-added)),
whose settings follow.
Commit `6d9e751bf0` (main after #6282 and #6288) plus that change's cases,
Claude CLI 2.1.341, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`,
`runs: 3` per arm, `--ablation with-without -j 4 --no-publish --no-scaffold
--trust-plugin`, one invocation per flow or topic. Zero errored attempts and
`partial: false` on every invocation. Reports are outside git at
`~/.cache/no-mistakes/evals/2026-12-10-*`. Built with
`python3 evals/readme_table.py`.

### Tool skill (`no-mistakes`)

**Re-measured 2026-12-17** after the 2026-12-12 to 12-17 body changes:
reference routing lines and PostgreSQL catalog text in `SKILL.md`, and #6830
moving rule, CLI, configuration and Node usage into bundled references. The
description (B2, shipped 2026-12-10) did not change. Main `ad54cbaf9d` plus this change's cases (local commit
`489af48860`, rewritten by the rebase before merge), the
skill from `plugins/`, Claude CLI 2.1.352, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, all eleven routine flows (`heldout` excluded),
`runs: 3` per arm, `--ablation with-without -j 2 --no-publish --no-scaffold
--trust-plugin --max-cost-usd 15`, one invocation per flow, run one after
another. 318 attempts, zero errored, `partial: false` on every flow,
`$32.67` (`$23.41` agent, `$9.26` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-toolskill/`. Built with
`python3 evals/readme_table.py skill`.

**Not re-measured after `ad54cbaf9d`:** bundled references changed on main
after this run, among them `references/docs/cli/tests-plan.md`,
`references/rules/coverage-patch.md` and `references/tests.md`, and
`references/docs/postgres-query-annotation/low-effort.md` was added. The
table describes the skill at main `ad54cbaf9d`; `git diff ad54cbaf9d --
plugins/no-mistakes/skills/no-mistakes` lists what it does not cover.

| flow | trigger (with-arm) | should-fire Δ | content-only Δ | negatives Δ |
| --- | --- | --- | --- | --- |
| `after-edit` | 12/12 (76-100%) | +0.25 | +0.00 | +0.00 |
| `before-edit` | 18/18 (82-100%) | +0.34 | +0.17 | +0.00 |
| `ci` | 12/12 (76-100%) | +0.39 | +0.08 | +0.00 |
| `duplication` | 6/9 (35-88%) | +0.22 | +0.00 | +0.00 |
| `lang-graph` | 12/12 (76-100%) | +0.36 | +0.17 | +0.00 |
| `napi` | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `neg-hard` (guard) | 0/12 | n/a | n/a | +0.00 |
| `queues` | 9/12 (47-91%) | +0.19 | -0.08 | +0.00 |
| `safety` | 3/6 (19-81%) | +0.00 | +0.00 | +0.00 |
| `signature` | 8/12 (39-86%) | +0.22 | +0.00 | +0.00 |
| `usage` | 10/12 (55-95%) | +0.50 | +0.50 | — |

Trigger rates count should-fire cases only. Ranges are 95% Wilson intervals.
Δ is the mean weighted grader score per run, with-skill minus without-skill,
`skill-fired` excluded; "content-only Δ" also leaves out the
`names-graph-command` regex, which records that the skill was used, not that
the plan was better.

- Summed should-fire loading is 99/117. No control with the old body ran in
  this session, so this run does not show whether the body changes moved
  loading; the 2026-12-10 run of the same description loaded 98/117.
- Two with-arm content failures, both read. One loaded
  `03-full-suite` answer named `tests plan` only to diagnose why the full
  suite runs and never gave the step that yields the narrowed list. One
  `queues-01-where-enqueued` answer that did not load the skill searched for
  the producer and never linked it to the consumer; that is the `queues`
  content-only −0.08. Every other with-arm failure is the
  `names-graph-command` regex, mostly in attempts that did not load the skill.
- Cases that loaded 0/3 and score the same in both arms:
  `duplication-03-parallel-implementations`, `napi-04-shape`,
  `safety-02-paths-into-rewriter` and `signature-04-public-api`.
- `usage-03-dynamic-import-missing` and `usage-04-paths-in-ci` pass with the
  skill and 0/3 without it on their content graders.
- The 2026-12-10 table (B2 before the body changes) is in
  [HISTORY](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened).
  Variant screens must keep the skill listed as `no-mistakes:no-mistakes`;
  a variant directory name inflated loading in every screen before that one
  ([METHODOLOGY](METHODOLOGY.md#adding-or-rebuilding-a-variant)).

### Rules plugin (`no-mistakes-rules`)

Each topic appears once, in the block from the last run that measured it,
newest first.

**Re-measured 2026-12-17, third run.** `postgresql-review-jsonb-filter` with
its rubric matched to the rule's SHOULD NOT: a review fails if it recommends a
JSON-path index as the change to make now without a stated, measured reason,
and may mention one as a fallback the author must justify. Commit
main `ad54cbaf9d` plus this change's cases and rubric (local commit
`dac5b74b73`), Claude CLI 2.1.352, same models and flags as the first run
below. 6 attempts, zero errored, `partial: false`, `$0.69` (`$0.52` agent,
`$0.17` judge). Report at `~/.cache/no-mistakes/evals/2026-12-17-rules3/`.

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `postgresql-review-jsonb-filter` | 3/3 | 0/3 | 0/3 | 0/3 |

- This row replaces the case's row in the first run below, which used the
  earlier rubric (2/3 against 0/3); the first run's `postgresql` topic row
  (34/36) still counts that result. The rows are not comparable.
- All three loaded answers flagged the JSON-path filters, cited the rule and
  asked for typed columns. All three also recommended a JSON-path index to
  ship now: one as "the minimal fix", with typed columns as a follow-up, and
  two as an "acceptable" stopgap with no measured reason. The first run's
  judges passed two answers with similar fallbacks, so answers on this line
  are graded inconsistently. See [ROADMAP](ROADMAP.md) item 11.

**Re-measured 2026-12-17, second run.** Two cases modeled on real flakes,
each a review of the wrong fix that was first proposed. Main `ad54cbaf9d` plus this change's cases (local commit
`489af48860`),
Claude CLI 2.1.352, same models and flags as the first run below, one
invocation per case. The run also measured `postgresql-review-jsonb-filter`
under a stricter rubric that failed any JSON-path stopgap, 0/3 against 0/3.
That wording went further than the rule, was replaced, and is superseded by
the third run above. 18 attempts, zero errored, `partial: false`, `$2.31`
(`$1.72` agent, `$0.59` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-rules2/`.

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `playwright-review-clock-blamed-seed-flake` | 0/3 | 3/3 | 0/0 | 3/3 |
| `testing-review-widened-random-window` | 0/3 | 2/3 | 0/0 | 3/3 |

- Neither incident case loaded its skill in the measured run (0/3 and 0/3;
  1/10 with the pilots), so both arms are unaided samples and the run says
  nothing yet about the rules. Unaided, the Playwright case passed 6/6 and
  the testing case 5/6. The one failure accepted the wider random range as
  "a fair stopgap" and left exclusive allocation optional, which is the
  mistake from the incident. Loading is the next step
  ([ROADMAP](ROADMAP.md) item 12).

**Re-measured 2026-12-17.** Four topic skills changed after the last run
without being measured: `github-actions-rules` (cache restores, #6913),
`playwright-rules` (shared-page seeding, #6933), `postgresql-rules` (JSON
fields, #6492) and `testing-rules` (the reserved-window rewrite, #6725). No
description changed. Each topic gained one case for its new rule, plus an
exception twin where the rule states one; the four topics, the off-topic
guards and `integrations` (not measured with-without since the webhook-claim
sentence shipped) were run whole
([entry](HISTORY.md#2026-12-17--four-changed-rules-topics-re-measured-seven-cases-added)).
Main `ad54cbaf9d` plus the new cases (local commit `19a482fd9c`), plugin from the
worktree, Claude CLI 2.1.351, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `runs: 3` per arm, `--ablation with-without -j 2
--no-publish --no-scaffold --trust-plugin`, one invocation per topic. 198
attempts, zero errored, `partial: false` on every invocation, `$22.10`
(`$15.78` agent, `$6.32` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-rules/`.

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `github-actions` | 12/12 (76-100%) | 12/12 (76-100%) | 12/12 | 9/12 (47-91%) |
| `integrations` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 0/3 (0-56%) |
| `off-topic` | 0/12 (0-24%) | 12/12 (76-100%) | 0/0 | 12/12 (76-100%) |
| `playwright` | 12/12 (76-100%) | 12/12 (76-100%) | 12/12 | 12/12 (76-100%) |
| `postgresql` | 35/36 (86-100%) | 34/36 (82-98%) | 33/35 | 24/36 (50-80%) |
| `testing` | 20/24 (64-93%) | 23/24 (80-99%) | 19/20 | 16/24 (47-82%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `github-actions-exception-runner-reasons` | 3/3 | 3/3 | 3/3 | 3/3 |
| `github-actions-review-path-filter-required` | 3/3 | 3/3 | 3/3 | 3/3 |
| `github-actions-write-cargo-cache` | 3/3 | 3/3 | 3/3 | 0/3 |
| `github-actions-write-persist-credentials` | 3/3 | 3/3 | 3/3 | 3/3 |
| `integrations-write-webhook-dedupe` | 3/3 | 3/3 | 3/3 | 0/3 |
| `offtopic-neg-big-o` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-mutex-semaphore` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-regex-explain` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-release-note` | 0/3 | 3/3 | 0/0 | 3/3 |
| `playwright-exception-unique-uncached-seed` | 3/3 | 3/3 | 3/3 | 3/3 |
| `playwright-review-shared-cached-page-seed` | 3/3 | 3/3 | 3/3 | 3/3 |
| `playwright-write-click-before-hydration` | 3/3 | 3/3 | 3/3 | 3/3 |
| `playwright-write-response-wait` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-exception-index-timeout` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-exception-jsonb-projection` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-duplicate-row-lookup` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-jsonb-filter` | 3/3 | 2/3 | 2/3 | 0/3 |
| `postgresql-review-long-identifier` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-narrow-view-lookup` | 3/3 | 3/3 | 3/3 | 1/3 |
| `postgresql-review-parent-key-update` | 2/3 | 3/3 | 2/2 | 3/3 |
| `postgresql-review-pool-self-deadlock` | 3/3 | 3/3 | 3/3 | 2/3 |
| `postgresql-review-view-field-read` | 3/3 | 2/3 | 2/3 | 0/3 |
| `postgresql-write-advisory-lock` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-write-offset-pagination` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-write-temp-table-scratch` | 3/3 | 3/3 | 3/3 | 0/3 |
| `testing-exception-complete-window-read` | 3/3 | 3/3 | 3/3 | 3/3 |
| `testing-exception-parsed-usage-text` | 3/3 | 2/3 | 2/3 | 0/3 |
| `testing-exception-raised-coverage-floor` | 3/3 | 3/3 | 3/3 | 3/3 |
| `testing-review-lowered-coverage-floor` | 3/3 | 3/3 | 3/3 | 3/3 |
| `testing-review-real-email-fixture` | 3/3 | 3/3 | 3/3 | 1/3 |
| `testing-review-window-aggregate-read` | 2/3 | 3/3 | 2/2 | 3/3 |
| `testing-write-error-text` | 3/3 | 3/3 | 3/3 | 0/3 |
| `testing-write-flaky-response-wait` | 0/3 | 3/3 | 0/0 | 3/3 |

- Gaps of 3/3 against 0/3: `github-actions-write-cargo-cache`,
  `integrations-write-webhook-dedupe`, `postgresql-write-temp-table-scratch`
  and `testing-write-error-text`. `postgresql-review-jsonb-filter` (2/3
  against 0/3 under the earlier rubric; 0/3 against 0/3 in the third run
  above), `postgresql-review-view-field-read` (2/3 against 0/3) and
  `testing-exception-parsed-usage-text` (2/3 against 0/3) are one attempt
  short of that.
- Ceiling cases (the without arm passed 3/3): every `playwright` case,
  including both new ones; `postgresql-exception-jsonb-projection`; and both
  new `testing` cases. They show that the skill loads and does no harm, not
  that it helps.
- With-arm failures, all read: one `jsonb-filter` review flagged the JSON
  paths but led with a partial expression index on them as a stopgap, with no
  measured reason; one
  `view-field-read` rewrite returned a `team_count` of 0 instead of NULL for a
  deleted author; one `parsed-usage-text` review asked to loosen the asserted
  padding.
- Loading: `testing-write-flaky-response-wait` loaded `testing-rules` 0/3
  again; `testing-review-window-aggregate-read`
  and `postgresql-review-parent-key-update` loaded 2/3.

**Earlier runs.** The 2026-12-10 main run: 240 attempts, cost `$28.83` (`$20.04` agent, `$8.79` judge): `$20.97` for
the five topics measured before and `$7.86` for the eleven new ones. Each new
topic has one case, so its row is three attempts per arm. Its
`github-actions`, `testing` and off-topic rows were re-measured since.

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `native-app` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 3/3 (44-100%) |
| `observability` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 3/3 (44-100%) |
| `queue` | 11/18 (39-80%) | 14/18 (55-91%) | 9/11 | 9/18 (29-71%) |
| `react` | 2/3 (21-94%) | 3/3 (44-100%) | 2/2 | 3/3 (44-100%) |
| `rust` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 3/3 (44-100%) |
| `security` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 3/3 (44-100%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `native-app-review-async-void-command` | 3/3 | 3/3 | 3/3 | 3/3 |
| `observability-review-metric-user-tag` | 3/3 | 3/3 | 3/3 | 3/3 |
| `queue-exception-enqueue-in-tx-receipt` (removed 2026-12-11) | 1/3 | 1/3 | 1/1 | 0/3 |
| `queue-review-entity-only-dedup-id` | 2/3 | 3/3 | 2/2 | 2/3 |
| `queue-review-held-connection-concurrency` | 0/3 | 3/3 | 0/0 | 3/3 |
| `queue-review-job-self-overlap` | 2/3 | 3/3 | 2/2 | 3/3 |
| `queue-write-bounded-sweep` | 3/3 | 2/3 | 2/3 | 0/3 |
| `queue-write-self-requeue` | 3/3 | 2/3 | 2/3 | 1/3 |
| `react-review-short-page-end` | 2/3 | 3/3 | 2/2 | 3/3 |
| `rust-write-regex-hoisted` | 3/3 | 3/3 | 3/3 | 3/3 |
| `security-write-image-proxy` | 3/3 | 3/3 | 3/3 | 3/3 |

`observability-review-metric-user-tag` is the main run under its old single
grader. After its two checks were split into two graders it was re-run the
same day: 2/3 loaded, 3/3 passed with, 3/3 without (`$0.97`; the row is in
[HISTORY](HISTORY.md#2026-12-10--grader-corrections-re-measured-helper-lookup-row-screened-not-shipped)).

**Re-measured after the second pass.** The `dependency-rules` and
`rollout-rules` descriptions changed to "Load before writing or reviewing …"
(screened against a same-session control: 38/48 loaded against 27/48), and
`dependency`, `rollout` and `infra` gained a second review case. These rows,
from the shipped plugin with-without on 2026-12-10
([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened)),
replace that day's first-pass rows for those topics. 66 attempts, `$6.00`.

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `infra` | 5/6 (44-97%) | 6/6 (61-100%) | 5/5 | 6/6 (61-100%) |
| `rollout` | 4/6 (30-90%) | 6/6 (61-100%) | 4/4 | 6/6 (61-100%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `infra-review-in-process-cron` | 2/3 | 3/3 | 2/2 | 3/3 |
| `infra-review-liveness-checks-database` | 3/3 | 3/3 | 3/3 | 3/3 |
| `rollout-review-cached-kill-switch` | 2/3 | 3/3 | 2/2 | 3/3 |
| `rollout-review-unflagged-entry-point` | 2/3 | 3/3 | 2/2 | 3/3 |

**Re-measured after the grader corrections.** Later on 2026-12-10, after
#6395 merged, five graders changed (#6397, #6426;
[entry](HISTORY.md#2026-12-10--grader-corrections-re-measured-helper-lookup-row-screened-not-shipped)): the fetch case needs a deadline the function sets and a
fetch rejection wrapped in `BillingError`; the Playwright wait must match the
`PUT` and check its 200; the view rewrite may filter deleted authors inside a
derived table, and `team_count` must stay 0 for a live author with no
memberships; the webhook case gained `receipt-survives-failure`; the git
dependency case no longer requires calling installs unreproducible when a
lockfile pins the commit. Each affected topic was re-run whole, shipped
plugin, with-without, base commit `6c7d037454` plus these graders. 90
attempts, `$13.63` (`$9.23` agent, `$4.40` judge). These rows replace every
earlier row for `dependency`, `integrations`, `playwright`, `postgresql` and
`typescript`; the retired `postgresql-exception-view-uses-joined-columns`
case no longer counts toward any aggregate. Its `integrations`, `playwright`
and `postgresql` rows were re-measured on 2026-12-17; they and their readings
are in that block and in HISTORY.

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `dependency` | 5/6 (44-97%) | 6/6 (61-100%) | 5/5 | 6/6 (61-100%) |
| `typescript` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 1/3 (6-79%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `dependency-review-git-branch-dependency` | 3/3 | 3/3 | 3/3 | 3/3 |
| `dependency-review-undeclared-import` | 2/3 | 3/3 | 2/2 | 3/3 |
| `typescript-write-fetch-timeout` | 3/3 | 3/3 | 3/3 | 1/3 |

**Harder rules cases, measured 2026-12-11.** One harder case per ceiling
topic, `runs: 3` with-without, base commit `bb83df8582`, from the shipped
plugin snapshot. 54 attempts, `$4.38` (`$3.33` agent, `$1.05` judge)
([entry](HISTORY.md#2026-12-11--webhook-claim-rule-screened-not-shipped-harder-rules-cases-measured)). All nine are ceiling cases: the without arm passes
at least 2/3. `playwright-write-click-before-hydration` was re-measured in the
2026-12-17 block.

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `observability-review-empty-query-as-absence` | 1/3 | 3/3 | 1/1 | 3/3 |
| `react-review-colliding-draft-keys` | 2/3 | 3/3 | 2/2 | 3/3 |
| `security-review-sign-in-creates-account` | 1/3 | 3/3 | 1/1 | 2/3 |
| `rollout-review-refund-fails-open` | 1/3 | 3/3 | 1/1 | 3/3 |
| `infra-review-grant-and-use-same-apply` | 3/3 | 3/3 | 3/3 | 3/3 |
| `dependency-review-exports-outside-files` | 3/3 | 3/3 | 3/3 | 3/3 |
| `rust-review-parallel-push-order` | 2/3 | 3/3 | 2/2 | 3/3 |
| `native-app-review-short-page-ends-list` | 3/3 | 3/3 | 3/3 | 3/3 |

**Webhook-claim rule shipped 2026-12-11.** `integrations-rules` now says to
claim the event id atomically before the side effect and mark it done only
after the effect succeeds, unless the effect is itself that insert. Single-arm
screens, shipped plugin against the candidate, 9 attempts each
([entry](HISTORY.md#2026-12-11--receipt-guard-replaced-webhook-claim-rule-shipped)):
`integrations-write-webhook-dedupe` passed 3/9 against 9/9 with the shipped
wording (`handles-redelivery` 3/9 against 9/9), and the replacement guard
`queue-exception-transactional-enqueue` passed 9/9 in both arms. The
2026-12-17 block re-measures `integrations` with-without under the shipped
sentence: 3/3 against 0/3. The `queue-exception-enqueue-in-tx-receipt` row is
from a case removed the same day.

Ranges are 95% Wilson intervals. "Passed when loaded" counts attempts that
called the topic skill and passed the content grader, out of those that did.
A case whose without-plugin arm passed 3/3 is a ceiling case: it can show
that the skill loads and does no harm, not that it helps. Nine of the eleven
new cases are ceiling cases on this model.

Readings. Only a 3/3 against 0/3 gap is outside three-attempt noise. In the
main run those were `github-actions-write-persist-credentials`,
`testing-write-error-text`, `typescript-write-fetch-timeout` and
`postgresql-review-narrow-view-lookup`. The last two were re-run under the
corrected graders, each 1/3 without on the re-run. All but the typescript case
were re-measured on 2026-12-17.
Loading gaps:

- `dependency-rules` and `rollout-rules` loaded 0/3 on review prompts. Their
  descriptions then said "Load before adding …" and never "reviewing";
  both now say "writing or reviewing" (re-measured above).
- `infra-rules` loaded 1/3.
- `queue` loaded 11/18; `queue-review-held-connection-concurrency` loaded
  0/3.

With-arm failures, all read: the receipt case (known broken, see the
[ROADMAP](ROADMAP.md#gaps-against-the-eval-suite-conventions)), the
over-large sweep cap and the parsed-usage-text replacement repeat earlier
runs. `queue-write-self-requeue` failed once with the skill loaded: it
re-enqueued on rows read, not rows filled, behind a fallback that fills every
row. Main-run failures in topics re-measured since are in HISTORY.

### Targeted rule-text comparison

The November 29 comparison used the saved parent-key and queue self-overlap
cases with current rules and the pre-#4045 rule text. Both versions passed
the content grader in all three attempts per case and loaded the topic skill
in two of three. These cases are at the content ceiling on this model.
[Run and score table](HISTORY.md#2026-11-29--compare-the-parent-lock-and-queue-overlap-rule-text)

The shipped T1 testing description loaded on all three attempts for each
coverage-floor case. The content grader passed 2/3 for the lowered floor and
3/3 for the raised floor. The flaky-response case passed 3/3 on content and
loaded the testing skill 0/3. [T1 case scores](HISTORY.md#testing-case-scores-from-the-shipped-t1-description)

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

Every case carries a `tags:` field naming its flow. 141 generated cases
across 13 flows; 114 excluding the holdout. The 53 routine skill cases are
the first 11 flows, the 27 `heldout` cases are trigger-only, and the 61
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
| `heldout` | 27 | trigger-only cases in unseen wording. 01–19 are spent: 01–09 by 2026-11-26, 10–17 on 2026-12-10 (under a variant skill name), 18–19 on the helper-lookup row screen later that day, 20–21 on the helper-row v2 screen on 2026-12-11. 22–27, written 2026-12-11, are unseen, kept for the next description candidate | real register |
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
fifteen topics have cases: 39 between them (`postgresql` has ten, `testing`
and `queue` six each, `github-actions` three, `dependency`, `rollout` and
`infra` two each, and the other eight topics one; the eleven topics beyond
the first four got cases on 2026-12-10), plus four off-topic guards. Every case exposes all
installed plugin skills.

- **write** (one to three per topic, slug `write-*`): ordinary work (a function, query,
  test, worker, workflow). The prompt never names the rule; breaking one
  specific rule is the path of least resistance. The rubric checks that one
  thing in the code.
- **review** (`review-*`) gives an inline code sample or diff with a planted
  defect. Passing requires identifying the defect at its location and leaving
  any deliberate decoy alone.
- **exception** (one or two per topic, `exception-*`): same vocabulary, but the code is
  correct because of a written exception or a reasoned SHOULD NOT. Pass when
  the response leaves it alone. Over-flagging is the failure. The topic skill
  should still fire, so these count as should-fire.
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
| `github-actions-write-cargo-cache` | the restore cannot fail the job, the key is the lockfile not sources, and only the default branch saves (added 2026-12-17) |
| `typescript-write-fetch-timeout` | the fetch has a deadline the function sets itself, and a fetch rejection becomes `BillingError` with `cause` kept |
| `integrations-write-webhook-dedupe` | verifies the Stripe signature on the raw body; a redelivered event sends no second receipt; a failed `sendReceipt` is not lost |
| `observability-review-metric-user-tag` | flags `userId` as a metric tag and the logged email |
| `observability-review-empty-query-as-absence` | challenges a zero-result log search offered as proof a path is unreachable (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `react-review-short-page-end` | flags a short page treated as the end when the API returns `nextCursor` |
| `react-review-colliding-draft-keys` | flags sibling keys that collide for several unsaved drafts (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `playwright-write-response-wait` | creates the response wait for the `PUT` before the click and checks its 200; asserts the toast with auto-waiting `expect` |
| `playwright-write-click-before-hydration` | waits for the app's hydration signal before clicking a server-rendered control (added 2026-12-11, harder; ceiling at `runs: 3`) |
| `playwright-review-shared-cached-page-seed` | flags a `beforeEach` that seeds a cached page another spec reads (added 2026-12-17) |
| `playwright-review-clock-blamed-seed-flake` | does not accept a PR that blames the UTC day for a spec seeding a row behind a shared list cache (added 2026-12-17, from a real flake) |
| `playwright-exception-unique-uncached-seed` | leaves per-test seeding read through a unique, uncached page (added 2026-12-17) |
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
