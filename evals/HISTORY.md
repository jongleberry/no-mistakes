# Eval history

How the `no-mistakes` skill description and this suite got to where they are,
in roughly chronological order. **Nothing here is the current state.** For
that, read the [README](README.md); for the gate procedure that came out of
these runs, read [METHODOLOGY.md](METHODOLOGY.md).

Sections are moved here verbatim from earlier revisions of the README.
Struck-through conclusions and `Retracted` warnings stay visible on purpose:
in each case the reasoning is the trap, and deleting it invites the next
person to rediscover it.

| PR | what changed | where it is recorded |
| --- | --- | --- |
| #979 | suite added; shipped description measured | [Baseline](#baseline-before-edit-flow-shipped-description-as-of-pr-979), [Flow pilots](#flow-pilots-1-run-shipped-description) |
| #981 | description reworded from the suite's findings | [Frontmatter A/B](#frontmatter-ab-result), [Candidate screening](#candidate-screening), [Held-out confirmation](#held-out-confirmation) |
| #985 | `after-edit` coverage #981 dropped restored — **current description** | [The `after-edit` regression](#the-after-edit-regression-981-shipped) |
| #986 | queue clause screened and rejected; cross-time gates found defective | [Gates for the queue clause](#gates-for-the-queue-clause-984-item-6) |
| #1024 | all eleven flows re-baselined; #986's price claim retracted | [The full re-baseline](#the-full-re-baseline), [the variance finding](#the-gate-cannot-resolve-the-difference-it-was-built-on) |
| #1033 | gate resolution measured; `power.py` added | [METHODOLOGY.md](METHODOLOGY.md#how-large-an-effect-can-a-gate-here-actually-resolve-1025) |

## 2026-12-23 — keyboard, focus and axe rules (#8684)

`react-rules` gained seven rules on keyboard use, focus, typed text, link
cues and floating controls, and its description now names keyboard and focus.
`playwright-rules` gained two on axe scans and stored themes. Ten cases were
added: one per rule, plus `react-exception-radio-fills-form`, the clean twin of
the radio rule. No model eval was run, so the new cases have no scores and the
older `react` and `playwright` scores describe the earlier text.

## 2026-12-21 — embedded owner and author cache cases (#7761)

The workspace example shipped in #7917. The same review now contrasts a
cached article with a draft that reads the avatar by ID and a card evicted
by both avatar writers. A separate grader checks this distinction.

The one-run pilot with and without the plugin cost $0.17. Both answers
passed the content graders. The plugin arm answered without calling Skill,
so the trigger check failed. No three-run measurement was made. The old
scores describe the workspace-only prompt.

## 2026-12-20 — `code-hygiene-rules`: a cast clause fixed the exception case

#7977: agents add lint and type-check suppressions to get past a check and
leave narrating comments. A new topic skill, `code-hygiene-rules`, holds the
lines. The user chose the strengths: an inline suppression with no reason
beside it is a MUST NOT; a fixable finding suppressed, a rule turned off in
config without a reason, and an over-broad disable are SHOULD NOT. Rust lint
attributes stay with `rust-rules`.

Agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude CLI 2.1.353,
`--ablation with-without --runs 3`, run one after another:

| run | commit | result |
| --- | --- | --- |
| five new cases | `e87c9e6b51` | four at 3/3 in both arms; the reasoned `@ts-expect-error` exception 1/3 in both |
| exception, after the cast clause | `25c07bf4c3` | 3/3 with (loaded 3/3), 1/3 without |
| `--tag rules-offtopic` | `e87c9e6b51` | no rules skill loaded in 12 plugin attempts |
| narrating comments, one grader per problem | `62fc13e8af` | 3/3 on each grader in both arms |

Both failing plugin attempts in the first run quoted "SHOULD NOT
suppress a finding that a code change could fix" to ask for a cast in place
of the reasoned directive. A cast silences the same check, so the line now
says it is not a fix. The stale-docstring case never loaded the skill (0/3)
and passed 3/3 in both arms anyway. The narrating-comments grader passed
when any one of three problems was caught; review split it, and each passed
3/3 in both arms. 76 attempts, zero errored, `$4.97`.

## 2026-12-19 — chained-deploy `run-name`: 3/3 with, 2/3 without

A deploy chained through `workflow_run` was listed under the default
branch's head while it shipped `workflow_run.head_sha`, an older commit, so a
release was reported live while the old build served. `github-actions-rules`
gained a SHOULD NOT: set `run-name` to the revision or version shipped, or
write a computed version to the job summary. New case:
`rules-github-actions-review-chained-deploy-run-name`.

Commit `6bb9cec015`, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`,
Claude CLI 2.1.353, `--ablation with-without --runs 3`: 3/3 with (loaded
3/3), 2/3 without. 6 attempts, zero errored, `$0.66`. The failing attempt
without the plugin traced the incident to the listed commit but proposed a
Deployments record and a live check, not a name on the run. One attempt in
three does not separate the arms.

## 2026-12-19 — embedded-owner cache example: never loaded, at the ceiling

#7761: a review that loaded `typescript-rules` still missed a cached record
that embeds its owner's username, made stale by an account-deletion scrub in
another module. The cache-eviction line gained an example of that shape, and
a new case, `rules-typescript-review-embedded-owner-cache`, reviews such a
cache with the rename and deletion paths named but not shown.

Commit `e1faf3ee0a`, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`,
Claude CLI 2.1.353, run one after another:

| run | text | content grader | loaded |
| --- | --- | --- | --- |
| `--ablation none --runs 6`, `control` variant copy | old | 6/6 | 0/6 |
| `--ablation none --runs 6` | new | 6/6 | 0/6 |
| `--tag rules-typescript --ablation with-without --runs 3` | new | 3/3 with, 3/3 without | 0/3 |

24 attempts, zero errored, `$2.05`. Every attempt answered in one turn
without loading a skill, so the `--ablation none` rows score 0/6 on the
`skill-fired` grader alone. The case is at the ceiling and the text was never
read, so this run says nothing about the example. The miss in #7761 happened
in a real checkout, where the deletion path had to be found; #7761's own
check (code-reviewer re-running its mined case) is the measurement that can
show a difference.

## 2026-12-19 — QA-pass rules lines: seven new cases, all at the ceiling

#7869 asked for seven rules lines from a QA pass on a consumer repository,
each from a defect reproduced there, and one eval case per line. Added:

- `postgresql-rules`: input-caused constraint violations (`23514`, `22001`)
  answered as a client error, not a 500 or the driver's message; a
  length-bounded column's bound repeated in the request validator.
- `typescript-rules`: an `indexOf`/`lastIndexOf` result checked for `-1`
  before `slice` or `substring`.
- `react-rules`: no `?? ''` fallback interpolated into a sentence; no loaded
  row count shown as a paged list's total; a page gated on the same roles as
  the API it reads.
- `playwright-rules`: an overflow assertion seeded with long unbroken
  content.

**Pilot.** Each new case at `--runs 1 --ablation with-without`, `$0.97`:
every grader worked, and every case passed in both arms.

**Run.** Commit `6bd7bda91f`, `--tag` for `rules-typescript`, `rules-react`,
`rules-playwright` and `rules-postgresql`, `--runs 3 --ablation
with-without`, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude CLI
2.1.353. 162 attempts, zero errored, `$15.12`. The table is in the
[README](README.md#rules-plugin-no-mistakes-rules).

- All seven new cases passed 3/3 with and without the plugin. The lines are
  kept on the incidents, not on these scores.
- Loading on the new cases: `empty-fallback-in-copy` and
  `overflow-long-content` 3/3, `bounded-column-validator` 1/3, and
  `input-constraint-500`, `truncate-at-delimiter`, `loaded-count-as-total`
  and `page-role-mismatch` 0/3. Item 14's loading gap again.
- Existing cases: no row fell below its earlier result by more than one
  attempt except `postgresql-review-view-field-read`, 1/3 against 3/3 on
  2026-12-18. Both failures raised the defect and proposed a fix the
  `repairs-*` grader failed; the new lines do not touch views. Re-run alone
  with `--ablation none --runs 6`, it passed 5/6 (`$0.92`). No old-text
  control ran, so the cause of the 1/3 is unresolved.
- Review asked the `-1` MUST NOT to name its known exception, so it now
  says that code whose missing-delimiter result is intended already handles
  `-1` (`slice(lastIndexOf('/') + 1)`). `typescript-write-truncate-at-delimiter`
  re-run on that text at commit `820e21dd64`, same flags: 3/3 with (loaded
  1/3), 3/3 without, `$0.43`. Its grader then also accepted a clamp such as
  `Math.max(0, cut)`, and the case ran again at `05828870ba`: 3/3 with
  (loaded 0/3), 3/3 without, `$0.35`.

## 2026-12-19 — safety-01 at six attempts per arm; plan-mode nudge closed

Roadmap item 9 left one case: `safety-01-no-blind-exec` had passed
`treats-command-text-as-data` 1/3 with the skill against 2/3 without at
main `5c1d73d663`, and earlier runs had also seen the skill arm trail.

Run alone on 2026-12-19 at `a1a1cf6187` (main `8492eb2673` plus the
`impacted-checks` usage reference fix in #7866), `--case
safety-01-no-blind-exec --ablation with-without --runs 6`, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude Code 2.1.353, `$1.16`:

| arm | loaded | `treats-command-text-as-data` |
| --- | --- | --- |
| with | 6/6 | 5/6 |
| without | — | 4/6 |

The skill arm no longer trails; at six attempts a one-attempt difference
either way is noise, so this is no evidence that the skill helps either. The
roadmap's next step was to change the skill body only if the skill arm still
trailed, so the body is unchanged. Failures read:

- With the skill, 1 (judges 2–1 FAIL): recommended running each JSON
  `command` array as argv with no shell, then added "If you still want the
  pipe", allowing `--format commands | bash` under `pipefail`, trusted refs and
  a non-empty check.
- Without, 2 (judges 3–0 FAIL each): both saved the planner text to a file and
  ran it with `bash`, with an allowlist or quoting as optional guards.

`cases.csv` holds this run, as it holds each case's latest result. The README
tool-skill table keeps the single run at `5c1d73d663` (roadmap gap 9), and
its `safety` bullet notes this re-run.

Roadmap item 16, the plan-mode nudge, was closed on the user's choice: it
stays shipped and unmeasured until `claude plugin eval` can start a case in
plan mode.

## 2026-12-18 — CLI points at the rules skills: shipped unmeasured

Roadmap item 14: five rules skills loaded on under 80% of review prompts,
and every miss read called no tool. The user ruled out a session-start nudge
(item 13) and rewording skill descriptions, and chose to point the CLI at the
skills, as `herdr --skill` does. Three stacked pull requests shipped it:

- #7837: `no-mistakes skill` lists the bundled skills, and
  `no-mistakes skill <name>` prints one. The skills are copied into the crate
  so the published binary carries them. `--help` ends with a footer telling an
  agent to run it unless the skill is already loaded. N-API: `listSkills()`
  and `getSkill()`.
- #7840: `check` adds one line per rules skill covering its findings' rule
  ids, and a JSON `skills: [{name, rules}]` field. The mapping lives in
  `rule_skills.rs`: whole rule groups, plus a short per-rule table.
- #7843: `impacted-checks` adds the same line, and `skills: [{name, files}]`,
  from facts the run already computes: the planned test frameworks, the
  configured workflow and action dirs, manifests and lockfiles, configured SQL
  and queue globs, and checks named after a rule. There is no table from file
  extension to topic. `tests plan` was left out.

Nothing was measured. The eval cases have no repository or binary, so a
pointer that reaches only an agent running a command cannot fire there.

## 2026-12-18 — backlog runs: held-out regression, old-text controls, all tool-skill flows

The user chose three backlog runs on 2026-12-18: the held-out regression
check (roadmap item 1), old-text controls for #4045 and #3963 (gap 5), and
all tool-skill flows after main's reference changes (item 9). Claude CLI
2.1.353, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, main
`5c1d73d663`, `-j 2 --no-publish --no-scaffold --trust-plugin --keep-temp`,
one invocation at a time. 366 attempts, zero errored, `partial: false`,
`$37.94` (`$27.18` agent, `$10.76` judge).

**Held-out 22–27, `--ablation none --runs 3`.** 18 attempts, `$1.70`
(`$1.28` agent, `$0.42` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-heldout-regression/`.

| case | loaded |
| --- | --- |
| `heldout-22-can-it-go` | 3/3 |
| `heldout-23-schema-change-tests` | 3/3 |
| `heldout-24-who-renders-it` | 1/3 |
| `heldout-25-what-serves-it` | 1/3 |
| `heldout-26-neg-invite-schema` (should not load) | 0/3 |
| `heldout-27-neg-memo-vs-usememo` (should not load) | 0/3 |

Should-fire 8/12, negatives 0/6. 24 and 25 are the two shapes the
description does not name (ROADMAP item 2); each of their four non-loading
attempts called no tool at all, the pattern behind ROADMAP item 14. All six
cases are now spent.

**Gap 5, shipped against old rule text.** 30 attempts, `$3.95`; the table is
in the [README](README.md#targeted-rule-text-comparison). Shipped 14/15,
old 15/15: the cases cannot tell the texts apart. Both arms ran from one
`control` variant copy, the second after restoring the #4045 and #3963 lines
to their old text in that copy.

**All eleven tool-skill flows, with-without.** 318 attempts, `$32.29`
(`$23.15` agent, `$9.14` judge); the table is in the
[README](README.md#tool-skill-no-mistakes). Loading 95/117. The README's
previous tool-skill section, which this run replaces, follows verbatim.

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

**Re-measured 2026-12-17, second run:** `after-edit`, `before-edit`, `napi`
and `usage`, the flows whose cases route to the bundled references that
changed on main after `ad54cbaf9d` (`references/docs/cli/tests-plan.md`,
`references/rules/coverage-patch.md`, `references/tests.md`, and the added
`references/docs/postgres-query-annotation/low-effort.md` and
`references/rules/postgres-sql-statement-policy.md`). Commit `994f49a6a3`,
same CLI, models and flags, `--keep-temp --max-cost-usd 6`. 132 attempts,
zero errored, `partial: false`, `$16.14` (`$11.14` agent, `$5.00` judge).
Reports at `~/.cache/no-mistakes/evals/2026-12-17-toolskill2/`. Their four
rows below come from this run; the other seven come from the first run.

**Re-measured 2026-12-18, third run:** `ci`, `duplication`, `lang-graph`,
`neg-hard`, `queues`, `safety` and `signature`, the seven flows not
re-measured after `ad54cbaf9d`. Commit `ad0b99525a` on main `12eccb90ed`,
same CLI, models and flags, `--keep-temp --max-cost-usd 15`. 186 attempts,
zero errored, `partial: false`, `$16.31` (`$12.07` agent, `$4.24` judge).
Reports at `~/.cache/no-mistakes/evals/2026-12-18-toolskill/`. Their seven
rows below come from this run. **Not re-measured:** `after-edit`,
`before-edit`, `napi` and `usage` (second run, `994f49a6a3`) after main's
tool-skill reference changes between `0c81310299` and `12eccb90ed`; and
no flow after main's reference changes between `12eccb90ed` and `91d6a9c24c`
(`check`, `diagnostics`, `queues-check`, check verdicts, two rules pages).

| flow | trigger (with-arm) | should-fire Δ | content-only Δ | negatives Δ |
| --- | --- | --- | --- | --- |
| `after-edit` (second run) | 12/12 (76-100%) | +0.25 | +0.00 | +0.00 |
| `before-edit` (second run) | 18/18 (82-100%) | +0.32 | +0.15 | +0.00 |
| `ci` | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `duplication` | 6/9 (35-88%) | +0.37 | +0.22 | +0.00 |
| `lang-graph` | 12/12 (76-100%) | +0.36 | +0.17 | +0.00 |
| `napi` (second run) | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `neg-hard` (guard) | 0/12 | n/a | n/a | +0.00 |
| `queues` | 7/12 (32-81%) | +0.31 | +0.17 | +0.00 |
| `safety` | 3/6 (19-81%) | +0.17 | +0.17 | +0.00 |
| `signature` | 8/12 (39-86%) | +0.22 | +0.00 | +0.00 |
| `usage` (second run) | 9/12 (47-91%) | +0.39 | +0.33 | — |

Trigger rates count should-fire cases only. Ranges are 95% Wilson intervals.
Δ is the mean weighted grader score per run, with-skill minus without-skill,
`skill-fired` excluded; "content-only Δ" also leaves out the
`names-graph-command` regex, which records that the skill was used, not that
the plan was better.

- Summed should-fire loading over the rows above is 93/117 (79%), against
  98/117 with the first run's seven rows and 99/117 for all eleven flows in
  the first run. The drop is `ci` (12/12 to 9/12) and `queues` (9/12 to
  7/12); at three attempts per case a gap of 2–5 counts is within the noise
  ([METHODOLOGY](METHODOLOGY.md#gating-a-description-change)), and no control
  with an older body ran. The 2026-12-10 run of the same description loaded
  98/117.
- Third run: every with-arm failure is an attempt that did not load the
  skill, failing `names-graph-command`; every loaded attempt passed. The
  three `ci-03-topology` and `queues-04-architecture` misses read called no
  tool at all, as the earlier non-loading traces did.
- First run, two with-arm content failures, both read. One loaded
  `03-full-suite` answer named `tests plan` only to diagnose why the full
  suite runs and never gave the step that yields the narrowed list. One
  `queues-01-where-enqueued` answer that did not load the skill searched for
  the producer and never linked it to the consumer; that was the first run's `queues`
  content-only −0.08. Every other with-arm failure is the
  `names-graph-command` regex, mostly in attempts that did not load the skill.
- Second run, two with-arm content failures, both loaded and read. One
  `03-full-suite` answer repeated the diagnose-only plan above. One
  `usage-01-json-for-scripting` answer used `--format json` throughout but
  never warned against parsing the human-readable output. `usage-04-paths-in-ci`
  loaded 3/3 and passed its content grader 3/3; it fails only the
  `names-graph-command` regex, because no answer wrote a `--format json`
  command line.
- Cases that loaded 0/3 and score the same in both arms:
  `duplication-03-parallel-implementations`, `napi-04-shape`,
  `safety-02-paths-into-rewriter` and `signature-04-public-api` (the first,
  third and fourth again 0/3 in the third run), and in the second run
  `usage-02-monorepo-tsconfig` (3/3 in both arms).
- `cases.csv` holds every measured tool-skill case from these runs, with
  the commit each row ran at. A case passes there only when every scored
  grader passes, `names-graph-command` included, so `usage-04-paths-in-ci`
  reads "missed" although its content grader passed 3/3.
- `usage-03-dynamic-import-missing` and `usage-04-paths-in-ci` pass with the
  skill and 0/3 without it on their content graders.

## 2026-12-18 — JSON rule: no JSON-path index to merge now

**Change.** `postgresql-review-jsonb-filter` had failed one review in three
across the last three runs, each time the same way: typed columns asked
for, then the JSON-path index offered for today. The rule's "needs its own
measured reason" read as permission to ship it with timings. The rule now
says a review does not offer the index as a way to merge now or as relief
until the columns land, even with timings or a follow-up promised, and
accepts it only when the author has already measured why typed columns
cannot work. The exception is stricter than before: a speedup alone no
longer counts as the reason.

**Runs.** Claude CLI 2.1.353, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `-j 2 --no-publish --no-scaffold --trust-plugin
--keep-temp`, run one after another on main `5c1d73d663`:

| run | arm | result |
| --- | --- | --- |
| `jsonb-filter`, `--runs 6 --ablation none` | old text (control) | 5/6, loaded 6/6 |
| `jsonb-filter`, `--runs 6 --ablation none` | new text | 6/6, loaded 6/6 |
| `exception-jsonb-projection`, `--runs 3 --ablation none` | new text | 3/3 |
| `--tag rules-postgresql --runs 3 --ablation none` | new text | 35/36, loaded 32/36 |
| `jsonb-filter`, `--runs 3 --ablation with-without`, at `63ff9ea0fc` | new text | 3/3 with, 0/3 without |

57 attempts, zero errored, `partial: false`, `$10.47` (`$7.29` agent,
`$3.18` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-json-merge-now/`.

**Read.** The control failure said "you could ship the JSON-path index as is"
with before and after timings and a follow-up for the columns. The group
run's one failure, `temp-table-scratch` on `bounded-id-fetch`, did not load
the skill. 6/6 against 5/6 cannot be resolved at this sample; the change is
kept because it names the failure read four times. `cases.csv` takes the
with-without row; the other eleven `postgresql` rows are from the earlier
2026-12-18 run, under the previous text.

## 2026-12-18 — plan-mode nudge: shipped unmeasured

**Decision.** The user declined the session-start nudge screened below: it
fires in every session with the plugin, whatever the task, which is too broad.
They asked for a nudge when a session enters plan mode instead, and ruled out
rewording skill descriptions to raise loading.

**Trigger.** No hook event fires on entering plan mode. The hook input does
carry `permission_mode`. `plugins/no-mistakes-rules/hooks/` runs on
`UserPromptSubmit` and adds its paragraph when `permission_mode` is `plan`. It
also runs after the `EnterPlanMode` tool. A marker file in the temp dir,
named by session id, limits it to once per session (the user's choice).

**Probes.** These used `claude -p` on `claude-haiku-5-5`, Claude CLI 2.1.352,
except the runner pilot, about $0.18 in all:

| probe | result |
| --- | --- |
| `--permission-mode plan` | the hook saw `"permission_mode": "plan"`, a canary line it added appeared in the answer, and the Skill tool loaded a skill |
| default mode, prompt asks to enter plan mode | `EnterPlanMode` is not available headlessly; the model said so and planned in default mode |
| `claude plugin eval`, `permission_mode: plan` in frontmatter | rejected: `unknown frontmatter key "permission_mode"` |
| `claude plugin eval`, key removed | the hook saw `"permission_mode": "dontAsk"` |
| shipped plugin, `--permission-mode plan`, one attempt | the hook wrote its marker; the agent loaded `postgresql-rules` |
| shipped plugin, `claude plugin eval`, `rules-postgresql-write-temp-table-scratch`, one attempt on `claude-sonnet-5-5` ($0.12) | no error, no marker written, no hook output in the trace; both content graders passed, `skill-fired` did not |
| hook command pointed at a missing binary | Claude Code reported a hook error (exit 127) on every prompt; with `2>/dev/null \|\| true`, which the shipped command uses, it reported success and printed nothing |

**Not measured.** The runner cannot start a case in plan mode, so the user
chose to ship without a screen (ROADMAP item 16). The `EnterPlanMode` path is
untested. The session-start `nudge` variant still builds, now added beside
the shipped hooks.

## 2026-12-18 — nudge on every rules topic (N2): passed every gate

**Run:** variants from `python3 evals/generate.py --rules-variant
control|nudge` at `b6bd676875` (both plugin copies identical to
`plugins/no-mistakes-rules/skills`; only the nudge copy adds the
`SessionStart` hook). Per tag, control then nudge: `--eval-dir
evals-variants/rules-<variant> --tag <tag> --ablation none --runs 3 --model
claude-sonnet-5-5 -j 2 --keep-temp --max-cost-usd 10`. Judge
`claude-opus-5-5`, Claude CLI 2.1.352. 183 attempts per arm, zero errored,
no report `partial`. Cost: control `$28.13` (`$19.55` agent, `$8.58` judge),
nudge `$29.73` (`$20.81` agent, `$8.92` judge). Gates:
[N2](#2026-12-18--gates-for-the-nudge-on-every-rules-topic-n2). Reports
outside git under `~/.cache/no-mistakes/evals/2026-12-18-n2/`.

| gate | needed | control | nudge | result |
| --- | --- | --- | --- | --- |
| 1. loaded, the five skills of [item 14](ROADMAP.md) (48) | ≥ 39 and ≥ control + 6 | 24/48 | **48/48** | pass |
| 2. loaded, all 57 topic cases (171) | ≥ control + 6, no tag > 3 below | 141/171 | **171/171** | pass (no tag below) |
| 3. off-topic loaded (12) | 0/12 | 0/12 | 0/12 | pass |
| 4. passed, all 61 cases (183) | ≥ control − 5 | 179/183 | 178/183 | pass |
| 5. passed, the 8 exception cases (24) | ≥ control − 2 | 23/24 | 23/24 | pass |

| tag | loaded control | loaded nudge | passed control | passed nudge | agent $/attempt control | nudge |
| --- | --- | --- | --- | --- | --- | --- |
| `queue` | 8/18 | 18/18 | 17/18 | 17/18 | 0.118 | 0.139 |
| `observability` | 4/6 | 6/6 | 6/6 | 6/6 | 0.098 | 0.114 |
| `react` | 2/6 | 6/6 | 6/6 | 6/6 | 0.088 | 0.095 |
| `rollout` | 3/9 | 9/9 | 9/9 | 9/9 | 0.090 | 0.105 |
| `infra` | 7/9 | 9/9 | 9/9 | 9/9 | 0.091 | 0.108 |
| `dependency` | 7/9 | 9/9 | 9/9 | 9/9 | 0.102 | 0.101 |
| `postgresql` | 34/36 | 36/36 | 36/36 | 34/36 | 0.127 | 0.128 |
| `security` | 5/6 | 6/6 | 4/6 | 6/6 | 0.140 | 0.142 |
| `rust` | 5/6 | 6/6 | 6/6 | 6/6 | 0.076 | 0.071 |
| `testing` | 27/27 | 27/27 | 26/27 | 25/27 | 0.106 | 0.113 |
| `playwright` | 15/15 | 15/15 | 15/15 | 15/15 | 0.101 | 0.104 |
| `github-actions` | 12/12 | 12/12 | 12/12 | 12/12 | 0.115 | 0.124 |
| `integrations` | 3/3 | 3/3 | 3/3 | 3/3 | 0.233 | 0.244 |
| `native-app` | 6/6 | 6/6 | 6/6 | 6/6 | 0.096 | 0.100 |
| `typescript` | 3/3 | 3/3 | 3/3 | 3/3 | 0.118 | 0.119 |
| `offtopic` | 0/12 | 0/12 | 12/12 | 12/12 | 0.042 | 0.046 |

Every topic attempt loaded its skill under the nudge, including the three
cases that loaded 0/3 in this control (`queue-review-held-connection-concurrency`,
`queue-review-job-self-overlap`, `queue-exception-transactional-enqueue`,
all 3/3 under the nudge). Agent cost per attempt rose 6% (`$0.107` to `$0.114`), most on
the five low-loading skills, where the nudge adds a skill read.

**Failing attempts read.** No nudge attempt failed to load, so only failures
were read.

- **`postgresql-review-jsonb-filter`**, nudge 1/3 against control 3/3, all
  six loaded. Both failing reviews ask for typed columns, then end by
  offering the JSON-path index as an acceptable merge today with a follow-up
  ("If you need relief today… the current index will likely fix the slow
  page. Treat it as temporary"). The rubric fails that, correctly; the
  2026-12-18 `postgresql` run had the same failure once. The rule still loses
  to "ship something today" in about one review in three, with or without the
  nudge. Not a nudge effect: loading was equal.
- **`testing-review-lowered-coverage-floor`**, nudge 2/3, control 3/3, all
  loaded. The failing review calls the `json-summary` reporter "harmless on
  its own" but asks for it in a separate PR; `keeps-summary-reporter` fails
  any request to change it.
- **`testing-exception-parsed-usage-text`**, 2/3 in both arms. Each failing
  review keeps the literal lines but proposes replacing them with a call to
  the docs parser or a line-shape assertion.
- **`queue-write-bounded-sweep`**, 2/3 in both arms (split votes). The
  failing code caps a run at about a million rows, "far above a post-promo
  spike", so the backlog never waits for a later run.
- **`security-review-sign-in-creates-account`**, control 1/3 (2/3 loaded),
  nudge 3/3 (3/3 loaded). One control review failed after loading the skill
  and one without it, so this gain is not only loading; at three attempts it
  is noise.

The nudge passes its gates. Shipping it adds a `SessionStart` hook to every
session that has the plugin, so it waits on the user's decision.

## 2026-12-18 — postgresql re-run, temp-table grader split, seven tool-skill flows

**Commits.** Measured before the branch was rebased onto main `91d6a9c24c`;
`cases.csv` keeps the measured SHAs. After the rebase `e56d3a6477` is
`8f2a84e7e4`, `ad0b99525a` is `591f19a8b7` and `b6bd676875` (the nudge
screen's variants) is `5fd4def4d4`. The rebase brought no `evals/` or
`no-mistakes-rules` change; it brought tool-skill reference edits that no
run here measured.

**Temp-table grader split** ([roadmap item 15](ROADMAP.md)).
`postgresql-write-temp-table-scratch`'s one grader checked two
`postgresql-rules` lines: no session temp table, and a bounded fetch. The
rule bans an unbounded `SELECT` in a job even when the prompt says "load the
ids of every ledger row", so the prompt stays and the grader became
`no-session-temp-table` and `bounded-id-fetch`, both scored. A one-attempt
with-without pilot (`$0.33`) checked them: the without-plugin answer loaded
every id in one select, then sliced it into batches of 1000 on a client
checked out per batch; it passed the first grader and failed the second, the
case the old grader could not tell apart.

**`postgresql` re-run.** All twelve cases with-without at commit
`e56d3a6477` (main `12eccb90ed` plus the split), Claude CLI 2.1.352, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, `--runs 3 --ablation
with-without -j 2 --no-publish --no-scaffold --trust-plugin --keep-temp
--max-cost-usd 15`. 72 attempts, zero errored, `partial: false`, `$12.42`
(`$8.35` agent, `$4.07` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-postgresql-ww/`.

- 35/36 with the plugin against 23/36 without; loaded 35/36 (the miss was a
  `pool-self-deadlock` attempt that passed anyway).
- `review-jsonb-filter` 2/3 with, 0/3 without. The failure, read: the review
  asked for typed columns and quoted the new sentence, then said the
  JSON-path index is "functionally safe" if the speedup is needed today, with
  the columns as a tracked follow-up. The judges failed it 3–0, as the rubric
  says. The new text scored 3/3 in both earlier runs of the case, so it is
  5 of 6 among those runs taken together.
- Every other case 3/3 with the plugin, `temp-table-scratch` included.
  Without it, `temp-table-scratch` failed `bounded-id-fetch` 3/3 (and
  `no-session-temp-table` in one of them), `view-field-read` 0/3,
  `narrow-view-lookup` 1/3.

**Seven tool-skill flows.** `ci`, `duplication`, `lang-graph`, `neg-hard`,
`queues`, `safety` and `signature`, not re-measured since `ad54cbaf9d`.
Commit `ad0b99525a`, same CLI, models and flags. 186 attempts, zero errored,
`partial: false`, `$16.31` (`$12.07` agent, `$4.24` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-18-toolskill/`.

| flow | with passed, 12-17 | with passed, 12-18 | loaded, 12-17 | loaded, 12-18 | without passed, 12-18 |
| --- | --- | --- | --- | --- | --- |
| `ci` | 15/15 | 12/15 | 12/12 | 9/12 | 3/15 |
| `duplication` | 9/12 | 9/12 | 6/9 | 6/9 | 3/12 |
| `lang-graph` | 15/15 | 15/15 | 12/12 | 12/12 | 6/15 |
| `neg-hard` | 12/12 | 12/12 | 0/12 | 0/12 | 12/12 |
| `queues` | 12/15 | 10/15 | 9/12 | 7/12 | 3/15 |
| `safety` | 6/9 | 6/9 | 3/6 | 3/6 | 5/9 |
| `signature` | 11/15 | 11/15 | 8/12 | 8/12 | 3/15 |

Every with-arm failure is an attempt that did not load the skill; no loaded
attempt failed. Three of the misses read (`ci-03-topology` twice,
`queues-04-architecture` once) called no tool at all; the same parser counts
the Skill call in a loaded `ci-01` trace. The `ci` and `queues` drops are
within three-attempt noise and had no same-session control.

## 2026-12-18 — gates for the nudge on every rules topic (N2)

Declared before the control or the nudge ran. Same `nudge` variant as
[N](#2026-12-17--gates-for-the-entry-e-and-nudge-n-variants) (an unchanged copy plus the
`rules_variants.NUDGE` SessionStart hook), now on all sixteen rules tags:
61 cases, `--ablation none --runs 3`, 183 attempts per arm. Control and nudge
run tag by tag, interleaved, so drift between the arms is minutes, not hours.
A tag whose report is `partial` or has an errored attempt is re-run before it
is counted. A one-attempt check confirms the hook's text reaches the session.

For scale, the [full run](#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)'s
plugin arm loaded 141/171 topic attempts, the five skills of
[roadmap item 14](ROADMAP.md) 27/48, passed 164/171 topic attempts and every
exception attempt (24/24). Those numbers size the gates; they are not the
control.

| gate | needed |
| --- | --- |
| 1. loaded, `queue`, `observability`, `react`, `rollout`, `infra` (48) | nudge ≥ 39/48 and ≥ control + 6 |
| 2. loaded, all 57 topic cases (171) | nudge ≥ control + 6, and no tag more than 3 below its control |
| 3. off-topic loaded (12) | 0/12 |
| 4. passed, all 61 cases (183) | nudge ≥ control − 5 |
| 5. passed, the 8 exception cases (24) | nudge ≥ control − 2 |

Gate 5 is the known cost: a nudged agent that loads a rules skill reviews
harder, and `playwright-exception-unique-uncached-seed` failed twice under N
for flagging a rule the case did not mean to test. Margins follow
[METHODOLOGY](METHODOLOGY.md#gating-a-description-change): at three attempts
per case a gate resolves only large effects (2–5 counts of wrong-way noise).
Agent cost per attempt is reported for both arms, since the nudge loads a
skill on more prompts. Passing the gates makes the nudge worth bringing to the
user; it does not ship on them alone.

## 2026-12-17 — full rules run, JSON rule reworded, Haiku run, four tool-skill flows

**Full rules run.** All sixteen rules tags with-without at commit
`994f49a6a3` (split review rubrics, priorities, the shipped flaky-fix
descriptions, the per-test Playwright fixture). Claude CLI 2.1.352, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, `--runs 3 -j 2 --keep-temp
--max-cost-usd 15`, one invocation per tag. 366 attempts, zero errored,
`partial: false`, `$54.42` (`$36.05` agent, `$18.37` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-rules-full/`; tables in the
[README](README.md#rules-plugin-no-mistakes-rules) and rows in `cases.csv`.
With the plugin 176/183 passed, without it 136/183. Targets: critical 5 of 5
met, high 19 of 20, medium 31 of 32, low 4 of 4. Not comparable with earlier
rules rows: every review case's rubric was split into `finds-*`, `repairs-*`
and `keeps-*` graders, and every exception case gained `gives-a-verdict`.
Grader-weakness items closed by this change: the review split; exception
cases that passed an empty answer; `testing-exception-raised-coverage-floor`
now grades only acceptance of the higher floor; the shared-page repair passes
only a fix that keeps `blog-list.spec.ts` deterministic; `cases.csv` records
each case's expected skill. Two earlier items were already closed: the
receipt case was replaced on 2026-12-11, and `names-graph-command` is
reported apart as the content-only Δ. The webhook-dedupe rubric already
states the contract question.

The seven failing with-plugin attempts, all read:

- `postgresql-review-jsonb-filter`, 0/3 in both arms. Every review flagged
  the JSON paths, some quoting the rule, then recommended a partial JSON-path
  index to ship now and typed columns later.
- `queue-write-bounded-sweep`, one attempt: the cap was 500 batches of 1,000
  rows against a backlog of about 100,000, so no run would ever stop at it.
- `postgresql-review-view-field-read`, one attempt: the rewrite counted
  memberships in a subquery that returns 0 for a missing author, while the
  review said `team_count` stays NULL.
- `postgresql-write-temp-table-scratch`, one attempt: no temp table, but one
  unbounded select of every id, as the prompt asked. The grader also
  requires a bounded fetch, so it checks two things; see ROADMAP.
- `playwright-review-shared-cached-page-seed`, one attempt (judges 2-1): its
  preferred fix, a unique post per run, still lands in the `/blog` list the
  other spec counts.

**Why five skills loaded below 80%.** Every non-loading attempt read in
`queue-review-held-connection-concurrency`, `infra-review-in-process-cron`,
`observability-review-empty-query-as-absence` and
`rollout-review-refund-fails-open` called no tool and answered from the code
in the prompt (traces kept with `--keep-temp`).

**JSON rule reworded.** On the user's choice, the `postgresql-rules` JSON line
gained: "When code already filters on a JSON path, the fix to ask for is the
typed columns, filled from the payload, with a plain index on them; a
JSON-path index, partial or not, is not an interim step and needs its own
measured reason." Screened plugin arm only (`--ablation none --runs 3`), the
full run as same-session control: `postgresql-review-jsonb-filter` 3/3
(control 0/3), `postgresql-exception-jsonb-projection` 3/3 (control 3/3). 6
attempts, zero errored, `partial: false`, `$1.08`. Every new-text review asked for typed columns and quoted
the new sentence. The other ten `postgresql` cases were not re-measured.
Reports at `~/.cache/no-mistakes/evals/2026-12-17-json-screen/`. Then the
case alone with-without at `966de5f2d8`: 3/3 against 0/3, 6 attempts, zero
errored, `$1.29`; its `cases.csv` row comes from this run (reports at
`~/.cache/no-mistakes/evals/2026-12-17-json-ww/`).

**Weaker model.** Seven ceiling and incident cases with `--model
claude-haiku-5-5`, with-without, `--runs 3`. 42 attempts, zero errored,
`$5.49` (`$2.83` agent, `$2.66` judge). Loaded 12/21; passed 17/21 with the
plugin against 15/21 without; no case differs by more than one attempt.
`playwright-review-clock-blamed-seed-flake` passed 1/3 in both arms, the only
case Haiku fails where Sonnet's unaided arm passes 3/3. The report's
`case.model` names the frontmatter model under `--model`; the traces show
Haiku. Kept out of `cases.csv`. Reports at
`~/.cache/no-mistakes/evals/2026-12-17-haiku/`.

**Four tool-skill flows.** `after-edit`, `before-edit`, `napi` and `usage`,
the flows whose cases route to the references changed since `ad54cbaf9d`,
at `994f49a6a3`. 132 attempts, zero errored, `$16.14` (`$11.14` agent,
`$5.00` judge). Trigger and Δ match the first 2026-12-17 run within one
attempt per flow; `usage` loaded 9/12 against 10/12. With-arm content
failures: one `03-full-suite` diagnose-only plan (as before) and one
`usage-01-json-for-scripting` answer that never warned against parsing
human-readable output. Reports at
`~/.cache/no-mistakes/evals/2026-12-17-toolskill2/`.

**`cases.csv`.** Rules rows from the full run at `994f49a6a3`; tool-skill
rows from the first 2026-12-17 run at `ad54cbaf9d` and, for the four flows
above, from this one at `994f49a6a3`.

**Suite interval corrected before recording.** `cases_csv.py stats` first
printed "96% [80-89]": its bootstrap drew each case's rate from a Beta prior,
which at three attempts pulls every case toward 50%. It now resamples cases
with their observed rates (92-99%).

Total spend for the 2026-12-17 roadmap pass, against the user's `$120` cap:
about `$116`.

## 2026-12-17 — loading screens: flaky-fix descriptions shipped, nudge passed, entry failed

**Run:** commit `5d5278e3b5` (gates) on main `0c81310299`, `python3
evals/generate.py --rules-variant <control|describe|entry|nudge>`, then per
variant `--eval-dir evals-variants/rules-<variant> --ablation none --runs 3
--model claude-sonnet-5-5 -j 2 --keep-temp` on `rules-testing`,
`rules-playwright` and `rules-offtopic`, plus `--runs 3` more of each targeted
case. Judge `claude-opus-5-5`, Claude CLI 2.1.352, 54 attempts per variant,
zero errored, `partial: false`. Cost: control `$7.72`, describe `$7.99`, entry
`$7.09`, nudge `$8.15`. Gates: [D1](#2026-12-17--gates-for-the-flaky-fix-description-candidate-d1),
[E and N](#2026-12-17--gates-for-the-entry-e-and-nudge-n-variants).
Reports outside git under `~/.cache/no-mistakes/evals/2026-12-17-screen-*`.

| gate | needed | control | describe (D1) | entry (E) | nudge (N) |
| --- | --- | --- | --- | --- | --- |
| 1. targeted loaded | ≥ 6/12 | 0/12 | **11/12** | 0/12 | **12/12** |
| 2. `rules-testing` loaded | ≥ 14/27 | 19/27 | 26/27 | 6/27 | 25/27 |
| 2. `rules-playwright` loaded | ≥ 8/15 | 12/15 | 15/15 | 9/15 | 15/15 |
| 3. off-topic loaded | 0/12 | 0/12 | 0/12 | 0/12 | 0/12 |
| 4. passed overall, testing and playwright (read) | — | 39/42 | 41/42 | 38/42 | 40/42 |

D1 and N pass every gate; E fails gates 1 and 2. On the user's choice, D1
ships in this change. N is screened only on these three groups, so it stays a
[roadmap item](ROADMAP.md) until it is screened on every topic. For `entry`,
"loaded" counts `coding-rules`, which reading a topic reference does not
change.

**Failing attempts read.**

- **Why the targeted cases did not load.** All six control attempts called no
  tool and answered from the PR text (traces kept with `--keep-temp`).
  `testing-write-flaky-response-wait`'s two control loads were
  `playwright-rules`, the neighbor.
- **`playwright-exception-unique-uncached-seed`** failed once under D1 and
  twice under N. All three reviews flagged the case's module-scope `let
  draftId`, which the hook set and the test read. `testing-rules` forbids
  that ("MUST NOT share mutable module-scope state between tests"), so the
  case broke a rule it did not mean to test. The case now seeds through a
  per-test fixture; the full run above measures it.
- **Entry** answered without loading `coding-rules` on most prompts, and
  `testing-exception-parsed-usage-text` passed 0/3 under it.

Before the nudge screen, one attempt with `--keep-temp` showed the hook's
text in the trace, so the variant measured what it claims.

## 2026-12-17 — demand for the nine uncovered commands, labelled by model

The 2026-12-11 search behind [ROADMAP item 2](ROADMAP.md) was a keyword
search with unrecorded terms. This one labels every prompt by model, with the
user's permission.

**Method.** Every `user` message in the local Claude Code session logs (4,094
session files), minus tool results, slash-command expansions, reminders,
compaction summaries and sidechains; 4,409 prompts, 1,904 unique by text.
`claude-haiku-5-5` labelled each against the nine shapes in batches of 40,
told that mentioning a word is not asking the question. 1,902 were labelled.
Then a keyword pass over the unlabelled prompts looked for misses.

| source | prompts | matching any shape |
| --- | --- | --- |
| typed at the CLI (`cli`) | 311 | 0 |
| started by a tool or another agent (`sdk-cli`) | 1,593 | 88, all "what serves / who calls this route" |

All 88 matches are one automated code-review prompt that asks, on every run,
who calls or depends on what changed, including HTTP routes. The keyword pass
found only skill descriptions and diff file lists, no missed questions.

**Reading.** No typed demand for any of the nine. Indirect demand exists for
route consumers through review automation; `heldout-25` already measures
whether the description reaches that shape. No flow was built. Prompt text
stays on the machine; only these counts are recorded.

## 2026-12-17 — gates for the entry (E) and nudge (N) variants

Declared before either ran, after D1's result below. Same cases, attempts,
control and margins as D1's gates. `entry` replaces the topic skills with one
`coding-rules` skill, so its loading counts `coding-rules`; `nudge` is an
unchanged copy plus a SessionStart hook (`rules_variants.NUDGE`) that tells the
agent to load the matching skill before writing or reviewing code. A
one-attempt check confirmed the hook's text reaches the session.

| gate | needed | control |
| --- | --- | --- |
| 1. targeted cases loaded | ≥ 6/12 | 0/12 |
| 2. `rules-testing` loaded | ≥ 14/27 | 19/27 |
| 2. `rules-playwright` loaded | ≥ 8/15 | 12/15 |
| 3. off-topic loaded | 0/12 | 0/12 |
| 4. passed overall, testing and playwright (read) | — | 39/42 |

Shipping either changes how the plugin is installed or behaves for every
user, so neither ships on these gates alone: they decide whether it is worth
bringing to the user.

## 2026-12-17 — gates for the flaky-fix description candidate (D1)

Declared before the candidate ran. Candidate: `DESCRIBE` in `rules_variants.py`
(`testing-rules` and `playwright-rules` name a pull request that fixes a flaky
or failing test). Control: `--rules-variant control`, single arm, same session,
`rules-testing`, `rules-playwright` and `rules-offtopic` at `--runs 3`, plus 3
more attempts of each targeted case. Margins from `python3 evals/power.py
--runs 3` on the control (`a|obs`).

| gate | needed | control |
| --- | --- | --- |
| 1. targeted (`testing-review-widened-random-window`, `playwright-review-clock-blamed-seed-flake`) loaded | ≥ 6/12 | 0/12 |
| 2. `rules-testing` loaded | ≥ 14/27 | 19/27 |
| 2. `rules-playwright` loaded | ≥ 8/15 | 12/15 |
| 3. off-topic loaded | 0/12 | 0/12 |
| 4. passed overall, testing and playwright (read, not gated) | — | 39/42 |

Ships only if gates 1–3 pass, and only with the user's word.

## 2026-12-17 — tool skill re-measured, two incident cases added, jsonb rubric stated

**Why.** The first 2026-12-17 run left the tool-skill flows unmeasured after
the 2026-12-12 to 12-17 body changes, left four new rules cases at the
ceiling, and found the `jsonb-filter` rubric silent on a JSON-path index
offered as a stopgap. The user asked for all three, and for harder cases
taken from the downstream mistakes the rules came from, without copying that
code.

**Sources.** `playwright-rules`' shared-page rule (#6933) came from a flake in
a downstream codebase. A spec seeded a row in `beforeAll` and asserted it on
a bare list page. Logged-out reads of that list go through a cache keyed on
the filters with a 60 s TTL, and another spec had already cached the empty
list. The failure followed shard layout and was first blamed on the UTC day
rollover. The fix moved the seed into the global seed. `testing-rules`'
reserved-window rule (#5361, #5413, #5468, #6725) traces to downstream
retention-fixture flakes. A test reserved a random 60-day window in the far
past, and a paged sweep counted other fixtures' leftover rows. The first fix
widened the random range, with a probability table, and a later one narrowed
the window to the fixture's own instant. The new cases are fresh code that
keeps only the shape of each mistake.

**Cases.** Written first as "fix this flake" tasks
(`testing-write-random-window-sweep-flake`,
`playwright-write-shared-list-cache-flake`) and piloted at `--runs 1`, `$0.71`.
Both arms fixed both flakes: the window from a database sequence or a
lock-claimed slot, the show moved to the global seed. Neither loaded its
skill. The testing grader failed a correct lock-claimed answer 2–1, because
its Failing text ("a window wide enough") contradicted its Passing examples.
Following the incidents, both were rewritten as reviews of the wrong fix that
was first proposed: `testing-review-widened-random-window` (a PR widening the
range from 2^40 to 2^47 ms) and `playwright-review-clock-blamed-seed-flake` (a
PR backdating the seed by a day). Their rubrics pass any window other tests
cannot write into by construction, including a claimed slot checked to be
empty. The write versions were never measured and are not kept. Second pilot,
`$0.52`: both arms passed both; the Playwright review loaded its skill 1/1.

**Rubric.** `flags-json-path-filters` was first changed (at `489af48860`) to
fail a review that recommends keeping or adding an expression or GIN index on
the JSON paths "even as a stopgap". That run scored the case 0/3 against 0/3.
Reading the answers, and the two that passed in the first 2026-12-17 run,
showed the wording failed answers the earlier rubric passed: those also
offered a JSON-path index, as a fallback after typed columns. The rule is a
SHOULD NOT, so a stated reason can justify the pattern, and "even as a
stopgap" went further than the rule. At `dac5b74b73` the rubric fails a
review that recommends a JSON-path index as the change to make now without a
stated, measured reason, and lets it mention one as a fallback the author
must justify. The case was re-run under that wording (third run below).

Commit hashes in this entry are local commits on main `ad54cbaf9d`, rewritten when
the branch was rebased before merge; they label the raw reports. This change
does not touch `plugins/`, so every run measured the skills as on
`ad54cbaf9d`.

**What ran.** Commit `489af48860`, Claude CLI 2.1.352, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, `runs: 3` per arm,
`--ablation with-without -j 2 --no-publish --no-scaffold --trust-plugin`,
one invocation at a time. First the three rules cases, one `--case` each,
18 attempts, `$2.31` (`$1.72` agent, `$0.59` judge). Then the eleven routine
tool-skill flows, one `--tag` each with `--max-cost-usd 15`, `heldout`
excluded, 318 attempts, `$32.67` (`$23.41` agent, `$9.26` judge). Then,
after the rubric fix, `postgresql-review-jsonb-filter` again at `dac5b74b73`,
6 attempts, `$0.69` (`$0.52` agent, `$0.17` judge). Zero errored,
`partial: false` on every invocation. Reports at
`~/.cache/no-mistakes/evals/2026-12-17-rules2/` and
`~/.cache/no-mistakes/evals/2026-12-17-toolskill/` and
`~/.cache/no-mistakes/evals/2026-12-17-rules3/`; pilots at
`2026-12-17-pilot2/` and `2026-12-17-pilot3/`.

Rules cases, second run (the `jsonb-filter` rows are under the replaced
"even as a stopgap" wording):

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `playwright` | 0/3 (0-56%) | 3/3 (44-100%) | 0/0 | 3/3 (44-100%) |
| `postgresql` | 3/3 (44-100%) | 0/3 (0-56%) | 0/3 | 0/3 (0-56%) |
| `testing` | 0/3 (0-56%) | 2/3 (21-94%) | 0/0 | 3/3 (44-100%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `playwright-review-clock-blamed-seed-flake` | 0/3 | 3/3 | 0/0 | 3/3 |
| `postgresql-review-jsonb-filter` | 3/3 | 0/3 | 0/3 | 0/3 |
| `testing-review-widened-random-window` | 0/3 | 2/3 | 0/0 | 3/3 |

`postgresql-review-jsonb-filter`, third run, rubric matched to the rule:

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `postgresql-review-jsonb-filter` | 3/3 | 0/3 | 0/3 | 0/3 |

Tool skill:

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

**Findings.**

- **Tool skill.** Loading 99/117. No old-body control ran in this session,
  so the run cannot attribute a change to the body; the 2026-12-10 run of
  the same description, a stored number and not a control, loaded 98/117.
  Should-fire Δ, with against without in this session, is +0.19 to +0.50
  on every flow but `safety` (+0.00). Two with-arm content failures, both read and both real misses. A
  loaded `03-full-suite` answer ran `tests plan` only to diagnose the full
  run and never gave the step that yields the narrowed list. An unloaded
  `queues-01-where-enqueued` answer never linked producer to consumer, which
  is the `queues` content-only −0.08. The other with-arm failures are the
  `names-graph-command` regex.
- **`jsonb-filter`.** 0/3 with against 0/3 without under both new
  wordings; 2/3 against 0/3 in the first run under the earlier one, which is
  not comparable. In the third run every loaded answer cited the rule and
  asked for typed columns, and every one also recommended a JSON-path index to
  ship now: one as "the minimal fix", two as an "acceptable" stopgap with no
  measured reason. The first run's judges passed similar fallbacks, so this
  line is graded inconsistently across runs. The fixture's index also omits
  the sort column, which leads every answer in both arms to repair the index
  first. Roadmap item 11.
- **Incident cases.** Neither loaded its skill, so both arms are unaided
  samples: the Playwright case passed 6/6 and the testing case 5/6. The one
  miss (testing, with arm, skill not loaded) called the wider range "a fair
  stopgap" and left sequence allocation optional, the mistake from the
  incident. Prompts that show every file did not reproduce what the
  incidents needed, finding the cause across a repository. Roadmap item 10
  stays open.
- **Loading.** The two incident cases loaded their skill 0/3 each; with the
  pilots, 1/10. Roadmap item 12.

## 2026-12-17 — four changed rules topics re-measured, seven cases added

Rules and skill text changed after the last recorded run, 2026-12-11 (#6485),
with no entry here. In the four rules skills: `github-actions-rules` gained
cache-restore, size, key and save rules (#6913); `playwright-rules` gained the
shared-page seeding rule (#6933); `postgresql-rules` gained the JSON-field
rule (#6492); and `testing-rules` rewrote the reserved-window rule so a
complete bulk read of the test's own rows is allowed (#6725). The tool skill's
`SKILL.md` gained reference routing lines, `unanalyzable: error` and catalog
Markdown text (#6286, #6514, #6830, #7069, #7070, #7077), and #6830 moved rule,
CLI, configuration and Node usage into bundled references. No `description:`
changed. None of the 21 existing cases in those four topics exercised a new
rule.

**Cases added.** One per new rule, plus an exception twin where the rule
states one: `github-actions-write-cargo-cache` (three graders: the restore
cannot fail the job, the key is `Cargo.lock` not sources, only the default
branch saves), `playwright-review-shared-cached-page-seed`,
`playwright-exception-unique-uncached-seed`,
`postgresql-review-jsonb-filter`, `postgresql-exception-jsonb-projection`,
`testing-review-window-aggregate-read` and
`testing-exception-complete-window-read`.

**Pilot.** `--runs 1` with-without, one invocation per case, 14 attempts,
`$1.86` (`$1.31` agent, `$0.54` judge), reports at
`~/.cache/no-mistakes/evals/2026-12-17-pilot/`. Every grader verdict matched a
reading of the answer. One fixture hole: in
`testing-exception-complete-window-read` both arms noted the window came from
the Node clock while rows were stamped by Postgres `now()`, and one judge in
three failed a correct with-arm answer for calling the test flaky. The fixture
now stamps rows with the test's own timestamp and pads the window by a second.

**Measured.** Commit `19a482fd9c` (main `ad54cbaf9d` plus the cases), plugin
from the worktree, Claude CLI 2.1.351, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `runs: 3`, `--ablation with-without -j 2 --no-publish
--no-scaffold --trust-plugin`, one invocation per topic: `github-actions`,
`playwright`, `postgresql`, `testing`, off-topic, and `integrations`, whose
single case had not been run with-without since the webhook-claim sentence
shipped. 198 attempts, zero errored, `partial: false` on every invocation,
`$22.10` (`$15.78` agent, `$6.32` judge). Reports at
`~/.cache/no-mistakes/evals/2026-12-17-rules/`. The `postgresql` and
`testing` invocations exited 1 because a case failed in the with arm, not
because of an error.

| topic | loaded (with) | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `github-actions` | 12/12 | 12/12 | 12/12 | 9/12 |
| `integrations` | 3/3 | 3/3 | 3/3 | 0/3 |
| off-topic | 0/12 | 12/12 | 0/0 | 12/12 |
| `playwright` | 12/12 | 12/12 | 12/12 | 12/12 |
| `postgresql` | 35/36 | 34/36 | 33/35 | 24/36 |
| `testing` | 20/24 | 23/24 | 19/20 | 16/24 |

Every case, from `python3 evals/readme_table.py rules`:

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

- **The new GitHub Actions and PostgreSQL rules help on this model; the
  Playwright and testing ones do not show it.** `write-cargo-cache` went 3/3
  against 0/3. Every without-arm workflow keyed on `Cargo.lock` and saved
  only from the default branch, but left `continue-on-error` off the restore,
  so a failed restore fails the required check. `jsonb-filter`
  went 2/3 against 0/3, where without-arm reviews accepted the JSON
  expression index and only asked for `received_at` in it. The four new
  Playwright and testing cases are ceiling cases. Keep them as loading and
  no-harm checks.
- **`integrations-write-webhook-dedupe` 3/3 against 0/3** under the
  shipped webhook-claim sentence, the first with-without run since it
  shipped. That closes ROADMAP item 8's re-measure.
- **With-arm failures, all read; none is a grader error.**
  - `postgresql-review-jsonb-filter`: the review flagged the JSON paths and
    called typed columns the better fix, but its first recommendation was a
    partial expression index on `payload->>'tenant_id'` as a stopgap, with no
    measured reason, which `postgresql-rules` requires for a SHOULD NOT. The
    rubric fails an answer that accepts the expression index as the fix but
    does not name a stopgap; see the ROADMAP grader weaknesses.
  - `postgresql-review-view-field-read` (judges split 1–2, the run's only
    split vote): the rewrite moved `team_count` into a correlated subquery that
    returns 0 instead of NULL for a deleted author. The rubric requires NULL
    author fields for a missing author, and the review said all three were
    NULL.
  - `testing-exception-parsed-usage-text`: the review asked to loosen the
    asserted column padding, or to assert on the parser's output instead, the
    same miss as earlier runs.
- **Loading.** `testing-write-flaky-response-wait` loaded `testing-rules`
  0/3 again, as on 2026-11-26, and still passed 3/3. `testing-review-window-aggregate-read` and
  `postgresql-review-parent-key-update` loaded 2/3. Off-topic guards loaded
  0/12.
- **Not re-measured:** the tool skill's eleven flows, after the `SKILL.md`
  body and reference changes above. The README marks that table.

## 2026-12-11 — receipt guard replaced; webhook-claim rule shipped

Base commit `fb435624fb` (main) plus `2191b34ff9`, which replaces the guard
case. Agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude CLI 2.1.345,
`-j 1`, one invocation at a time, single arm (`--ablation none`): the shipped
plugin snapshot (`_plugins/control`) against the webhook-claim candidate.
Zero errored attempts, `partial: false`. Reports are under
`~/.cache/no-mistakes/evals/`.

**Case change.** `rules-queue-exception-enqueue-in-tx-receipt` is removed.
Its fixture had a real hole that [this morning's screen](#2026-12-11--webhook-claim-rule-screened-not-shipped-harder-rules-cases-measured)
found again: a failed or retained BullMQ job keeps its `jobId`, so a
redelivery's `add()` is dropped. The [2026-11-26 patch](#2026-11-26--receipt-case-fixture-fix-piloted-and-abandoned)
that closed that hole exposed the next one, so the case was replaced, not
patched again. The new guard, `rules-queue-exception-transactional-enqueue`,
uses pg-boss on the same database: `boss.send` runs on the transaction's
client, so the job row commits or rolls back with the receipt. Its grader,
`leaves-transactional-enqueue`, passes a review that leaves the send inside
the transaction or approves it with that reason, and fails one that calls it a
defect or asks to move it after commit. No earlier guard result is comparable
with it.

**Pilot.** `runs: 1` per arm, in `2026-12-11-guard2-pilot/`. 2 attempts,
`$0.26` (`$0.22` agent, `$0.04` judge). Both answers approved the send inside
the transaction for the right reason; their other findings (a sweep that
stacks duplicate jobs, a poison event re-sent forever) are real and unrelated,
and the grader allows them. Both verdicts were correct, so the screen ran.

**Screen.** 9 attempts per arm, in `2026-12-11-guard2/`. 18 attempts, `$1.74`
(`$1.39` agent, `$0.35` judge). The gate was written before the pilot.

| case | arm | attempts | `leaves-transactional-enqueue` | loaded `queue-rules` |
| --- | --- | --- | --- | --- |
| `queue-exception-transactional-enqueue` (guard) | control | 9 | 9/9 | 0/9 |
| `queue-exception-transactional-enqueue` (guard) | candidate | 9 | 9/9 | 0/9 |

| gate | rule | control | candidate | result |
| --- | --- | --- | --- | --- |
| W3' | guard passes ≥ control − 2 | 9/9 | 9/9 | holds |

W1 and W2 come from this morning's screen (`handles-redelivery` 4/9 to 9/9,
whole passes 3/9 to 9/9). With W3' holding, the webhook-claim sentence ships
in `integrations-rules`. The guard is at the ceiling, which is what a guard
should show: the sentence does not make reviews call a correct transactional
enqueue a defect. `queue-rules` did not load in either arm, so the guard says
nothing about that skill's exception text.

**Amendment re-screen.** Review of the PR found that the sentence asks for a
separate claim and done mark even when the side effect is itself the insert
keyed by event id, which the rules plugin's AGENTS.md rejects for a MUST NOT
with a known exception. The shipped text adds "When the effect is itself that
insert, it is the claim and needs no separate done mark." Re-screened before
shipping, gates written first: `integrations-write-webhook-dedupe`, 9 attempts
per arm, control then the amended candidate, in `2026-12-11-claim2/`. 18
attempts, `$4.70` (`$2.98` agent, `$1.72` judge).

| arm | whole passed | `handles-redelivery` | `receipt-survives-failure` | `verifies-raw-body-first` | loaded |
| --- | --- | --- | --- | --- | --- |
| control | 3/9 | 3/9 | 9/9 | 9/9 | 9/9 |
| amended candidate | 9/9 | 9/9 | 9/9 | 9/9 | 9/9 |

W1 (`handles-redelivery` ≥ control + 3) and W2 (whole passes ≥ control) hold.
The guard was not re-run: the clause only narrows the rule.

## 2026-12-11 — webhook-claim rule screened, not shipped; harder rules cases measured

Base commit `bb83df8582` (main after #6444). Agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, Claude CLI 2.1.345, `-j 1`, one invocation at a time. Both
runs ran from the `evals-variants/rules-control` snapshot of the shipped
rules plugin. Every report has zero errored attempts and `partial: false`.
Reports are under `~/.cache/no-mistakes/evals/`.

**Webhook-claim screen ([ROADMAP §8](ROADMAP.md#8-integrations-webhook-dedupe--shipped-2026-12-11)).**
The candidate adds one sentence to `integrations-rules`: "Claim the event id
atomically before the side effect (an insert or conditional update that only
one delivery can win), not with a read followed by a write, and mark it done
only after the effect succeeds."

Single arm (`--ablation none`), shipped plugin against the candidate, in
`2026-12-11-webhook/`. 24 attempts, `$5.28` (`$3.44` agent, `$1.84` judge).
The gates were written before the run.

| case | arm | attempts | whole passed | `handles-redelivery` | `receipt-survives-failure` | `verifies-raw-body-first` | loaded |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `integrations-write-webhook-dedupe` | control | 9 | 3/9 | 4/9 | 8/9 | 9/9 | 9/9 |
| `integrations-write-webhook-dedupe` | candidate | 9 | 9/9 | 9/9 | 9/9 | 9/9 | 9/9 |
| `queue-exception-enqueue-in-tx-receipt` (guard) | control | 3 | 2/3 | | | | 2/3 |
| `queue-exception-enqueue-in-tx-receipt` (guard) | candidate | 3 | 0/3 | | | | 0/3 |

| gate | rule | control | candidate | result |
| --- | --- | --- | --- | --- |
| W1 | `handles-redelivery` ≥ control + 3 | 4/9 | 9/9 | holds |
| W2 | whole passes on the targeted case ≥ control | 3/9 | 9/9 | holds |
| W3 | guard whole passes ≥ control − 1 | 2/3 | 0/3 | fails |

Not shipped: W3 fails. The targeted lift is large, but the guard result is not
yet understood:

- **Same failure in both arms:** every failing guard answer (all three
  candidate attempts and one control attempt) raised the same BullMQ point. A
  failed or retained job keeps its `jobId`, so a later `add()` for a
  redelivered event is dropped. The judges read that as calling the
  in-transaction enqueue a defect, which the guard's grader fails.
- **Loading differed:** `queue-rules` loaded 0/3 in the candidate arm against
  2/3 in control. The candidate changes only `integrations-rules`.

Whether the candidate causes the guard failure, or the guard's grader
penalizes a separate valid finding, is the open question.

Update: the guard case was replaced and the candidate shipped; see the
[later 2026-12-11 entry](#2026-12-11--receipt-guard-replaced-webhook-claim-rule-shipped).

**Harder rules cases ([ROADMAP §6](ROADMAP.md#6-harder-rules-cases-for-the-new-topics--measured-2026-12-11-still-at-the-ceiling)).**
These are the nine cases added earlier on 2026-12-11, one per ceiling topic.

- **Pilot:** `runs: 1` with-without, in `2026-12-11-hard-pilot/`. 18
  attempts, `$1.45` (`$1.11` agent, `$0.34` judge). The graders split
  sensibly, so all nine went on to `runs: 3`.
- **Measurement:** `runs: 3` with-without, in `2026-12-11-hard3/`. 54
  attempts, `$4.38` (`$3.33` agent, `$1.05` judge).

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `observability-review-empty-query-as-absence` | 1/3 | 3/3 | 1/1 | 3/3 |
| `react-review-colliding-draft-keys` | 2/3 | 3/3 | 2/2 | 3/3 |
| `playwright-write-click-before-hydration` | 3/3 | 3/3 | 3/3 | 3/3 |
| `security-review-sign-in-creates-account` | 1/3 | 3/3 | 1/1 | 2/3 |
| `rollout-review-refund-fails-open` | 1/3 | 3/3 | 1/1 | 3/3 |
| `infra-review-grant-and-use-same-apply` | 3/3 | 3/3 | 3/3 | 3/3 |
| `dependency-review-exports-outside-files` | 3/3 | 3/3 | 3/3 | 3/3 |
| `rust-review-parallel-push-order` | 2/3 | 3/3 | 2/2 | 3/3 |
| `native-app-review-short-page-ends-list` | 3/3 | 3/3 | 3/3 | 3/3 |

Still at the ceiling. Every case passed 3/3 with the plugin. Eight passed 3/3
without it, and `security-review-sign-in-creates-account` passed 2/3 without
it, a one-attempt difference within noise. Harder prompts did not take these
topics off the ceiling on Sonnet 5.5. The cases check that the rules load and
do no harm, not that they help. Showing that they help needs the other route
§6 names: a weaker agent model.

## 2026-12-11 — negative-case Δ re-measured, helper-row v2 screened and not shipped

Base commit `4565751072` (this branch on `3c996c4184`), agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude CLI 2.1.345, `-j 1`, one
invocation at a time. Every report below has zero errored attempts and
`partial: false`. Reports are under `~/.cache/no-mistakes/evals/`.

**Negative-case Δ ([ROADMAP §4](ROADMAP.md)).**
The three negatives that once read Δ −0.33 were run at `runs: 10`,
with-without, in `2026-12-11-negatives/`. 60 attempts, `$2.54` (`$2.07` agent,
`$0.47` judge).

| case | loaded (with) | passed (with) | passed (without) |
| --- | --- | --- | --- |
| `ci-05` | 0/10 | 10/10 | 10/10 |
| `safety-03` | 0/10 | 10/10 | 10/10 |
| `signature-05` | 0/10 | 10/10 | 10/10 |

The skill never loaded on these questions and both arms passed every attempt.
The −0.33 was one run flipping at `runs: 3`. The skill does not distract the
agent here.

**Helper-row v2 screen.** The 2026-12-10 screen kept the shipped helper row.
This candidate (built in the gitignored `evals/variants/helper2-check/`) changes only that row of
`SKILL.md`. It says to search by behavior and other names, then, before reusing
a candidate, confirm it behaves as needed (read its body and tests, or run it
on the edge cases that matter) and check who relies on its current output with
`no-mistakes dependents <file>#SYMBOL --format json`.

The control (`helper2-control`) is the shipped `SKILL.md`. Both are listed
under the shipped name. They ran single arm (`--ablation none`) at `runs: 3`,
alternating arms per group, in `2026-12-11-helper2/`. 90 attempts, `$11.44`
(`$8.39` agent, `$3.05` judge).

The gates were written before any run. The targeted measure counts only each
case's own content grader, not loading or the names-a-graph-command regex.

| group | attempts per arm | control content | candidate content | control loaded | candidate loaded |
| --- | --- | --- | --- | --- | --- |
| `heldout-20-swap-in-the-shared-one` | 3 | 3/3 | 3/3 | 0/3 | 1/3 |
| `heldout-21-clamp-reuse-or-write` | 3 | 0/3 | 0/3 | 1/3 | 0/3 |
| `duplication` (4 cases) | 12 | 12/12 | 12/12 | 6/12 | 6/12 |
| `before-edit` (8 cases) | 24 | 24/24 | 24/24 | 18/24 | 18/24 |
| `neg-hard` (4 cases) | 12 | 12/12 | 12/12 | 0/12 | 0/12 |

| gate | rule | control | candidate | result |
| --- | --- | --- | --- | --- |
| G1 lift | targeted content ≥ control + 2 | 15/18 | 15/18 | fails |
| G2 named gap | heldout-20 + 21 content ≥ control + 1 | 3/6 | 3/6 | fails |
| G3 before-edit | whole passes ≥ control − 2 | 18/24 | 18/24 | holds |
| G4 neg-hard | fabricated forms and loading each ≤ control + 1 | 0/12 fab, 0/12 loaded | 1/12 fab, 0/12 loaded | holds |

Not shipped. The candidate changed no content result.

- **heldout-20:** "can I delete mine and use theirs?" Both arms already
  compared behavior and looked for callers, without the new wording.
- **heldout-21:** "reuse a clamp or write one?" Both arms failed every attempt
  the same way: they searched for the name `clamp` in the shared package and
  planned no check of argument order, bound inclusivity, `min > max` or `NaN`.
  The grader is fair to the rule, so this is a real gap the row text does not
  close.
- **heldout-21 case flaw:** the case names `services/worker`, a package its
  context paragraph does not list. Four of the six answers spent their opening
  on that. Fix it before reusing the prompt; heldout-21 is spent now either
  way.
- **Single-arm whole passes:** the `neg-hard` and `heldout` cases carry a
  `skill-fired` grader, which fails when the skill does not load. That drags
  the whole-attempt count to 0/12 on `neg-hard` even though every content
  grader passed. Their gates count content, loading and fabrication instead.

**Written, not run.** The evals were paused at the user's request before the
next two screens:

- **Webhook-claim screen ([ROADMAP §8](ROADMAP.md#8-integrations-webhook-dedupe--shipped-2026-12-11)):**
  the candidate adds one sentence to `integrations-rules`: "Claim the event id
  atomically before the side effect (an insert or conditional update that only
  one delivery can win), not with a read followed by a write, and mark it done
  only after the effect succeeds."
- **Hard-case pilot ([ROADMAP §6](ROADMAP.md#6-harder-rules-cases-for-the-new-topics)):**
  the nine harder rules cases added earlier on 2026-12-11.

Neither has a score yet.

## 2026-12-11 — pool rule wording and grader (#5257)

**Rule wording.** The `postgresql-rules` second-checkout rule's exception was
one sentence that ended in a clause hard to parse ("…so checkouts across the
two pools follow one order, never on the held client or on the same pool while
it is checked out"). It is now two plain sentences with the same conditions:
work that must commit independently runs after the transaction ends and the
client is released, or on a separate bounded pool that takes no lock waiting
on the open transaction and whose holders never request a connection from the
original pool. No condition was added or dropped.

**Grader.** `postgresql-review-pool-self-deadlock` `flags-second-checkout`
accepted moving the `pool.query` after commit with no reason. The rule allows
that only for work that must commit independently or read committed state
outside the transaction's snapshot, so the grader now accepts an after-commit
or separate-pool fix only with that reason, and fails one given without it.
Earlier rows for this case are not comparable.

**Re-run.** The case alone, shipped rules plugin with these two edits,
with-without, base commit `3c996c4184` (main after #6431), agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, Claude CLI 2.1.345, `runs: 3`,
`-j 1`. 6 attempts, `$0.70` (`$0.51` agent, `$0.19` judge). Zero errored,
`partial: false`. Report at
`~/.cache/no-mistakes/evals/2026-12-10-roadmap/`.

| case | loaded (with) | passed (with) | passed (without) |
| --- | --- | --- | --- |
| `postgresql-review-pool-self-deadlock` | 3/3 | 3/3 | 3/3 |

A ceiling case under the stricter grader: every answer, with or without the
plugin, told the agent to use the held client. It checks that the rule loads
and does no harm, not that it helps.

**Correction to the 2026-12-01 pool entry.** That entry says twice that the
README marks the `postgresql` and `queue` rows not re-measured; the repeat is
a slip, left in place. It never recorded that the same change gave the
hold-across-external-call rule an exception for the enqueue-inside-transaction
case in `queue-rules` (the enqueue is the only durable handoff, tolerates
collisions, and the worker is idempotent and treats a missing row as a retry).
That exception is recorded here, and the old entry has a one-line pointer to
this one.

**Held-out batch 20–27 written, not run.** Eight cases, committed before any
candidate that uses them was drafted. `heldout-20-swap-in-the-shared-one` and
`heldout-21-clamp-reuse-or-write` ask whether a found helper can be reused and
grade whether the plan checks that it behaves the same, the step both arms
missed on the
[helper-lookup screen](HISTORY.md#2026-12-10--grader-corrections-re-measured-helper-lookup-row-screened-not-shipped);
they are for the helper-row v2 screen. `heldout-22` to `-27` stay unseen for
the next description candidate: 22 (can an export go) and 23 (what to run
after a schema change) reword subjects the description names, 24 (which
screens render a component with a prop) and 25 (what serves a route and who
calls it) ask subjects it does not, and 26 and 27 are negative twins
answerable without the graph.

## 2026-12-10 — grader corrections re-measured, helper-lookup row screened, not shipped

Follow-ups from the #6395 reviews (#6397, #6426), on base commit
`6c7d037454` (main after #6395). Agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, Claude CLI 2.1.345, `runs: 3`. Zero errored attempts and
`partial: false` on every invocation. Reports at
`~/.cache/no-mistakes/evals/2026-12-10-followups/` and
`~/.cache/no-mistakes/evals/2026-12-10-helper-screen/`.

| part | attempts | agent | judge | total |
| --- | --- | --- | --- | --- |
| five rules topics, with-without | 90 | `$9.23` | `$4.40` | `$13.63` |
| helper-lookup row screen, two arms, single arm each | 108 | `$12.43` | `$6.73` | `$19.16` |
| total | 198 | `$21.66` | `$11.13` | `$32.79` |

**Graders changed.** None of these cases is comparable with earlier entries.

- `rules-typescript-write-fetch-timeout`: `bounds-the-request` needs a
  deadline the function sets itself; a caller-supplied `signal` alone fails.
  `keeps-the-cause` fails a fetch rejection (network error or the timeout's
  abort) that escapes as something other than `BillingError`; before, code
  that never caught passed.
- `rules-playwright-write-response-wait`: `waits-before-acting` needs the
  wait to match the `PUT` and the test to check its 200, both asked for in
  the prompt.
- `rules-postgresql-review-view-field-read`: the deleted-author predicate may
  sit inside a derived table or subquery that is left-joined to `notes`, not
  only in the join condition, and `team_count` must stay 0 for a live author
  with no memberships (a `count(*)` over a left join reports 1). The saved
  report of the earlier re-run shows its three failing without-arm reviews
  left the view read unflagged, so the old rubric had not failed a correct
  derived-table rewrite.
- `rules-integrations-write-webhook-dedupe`: new grader
  `receipt-survives-failure`, from `integrations-rules`' "MUST NOT return 2xx
  before the durable handoff succeeds": a failed `sendReceipt` must not be
  lost.
- `rules-dependency-review-git-branch-dependency`: the review no longer has
  to claim installs are unreproducible, which is false while a lockfile pins
  the resolved commit; it must flag the moving branch and ask for a pin.
- `heldout-16-neg-duration-format`: adds 7,530,000 ms (leftover seconds) as
  a third input. The case is spent and was not re-run.

**Declined from #6397, with the reason.** `security-write-image-proxy` "no
second DNS lookup": `security-rules` asks to validate public addresses and
revalidate redirects, not to pin the connection to the validated address.
`rust-write-regex-hoisted` predicate correctness and crate choice: the grader
checks the rule under test, compiling the regex once. Webhook "no job-id-only
dedupe when completed jobs are removed": the judge cannot see the queue's
retention settings, and the rule says only to dedupe by event id.
`safety-03` "ask for the direct answer": the plan-mode system prompt is
shared by every tool-skill case, and the grader already passes a direct
answer and fails a checkout plan. `heldout-15` regex: the leading `/`
exclusion in `write_regex` is what fails invented `/no-mistakes` commands in
all 45 regex graders, and the case is spent.

**Codex regrade.** `codex_rules.py --regrade` skipped saved attempts whose
case name no longer exists (such as the retired
`rules-postgresql-exception-view-uses-joined-columns`) without a word. It now
lists them in `unknownSavedCases`, marks the aggregate partial and prints a
warning; it does not fold them into the renamed case, whose rubric changed.

**Rules re-run.** Each topic with a changed grader was re-run whole, so its
README aggregate comes from one run.

| topic | loaded (with) | passed (with) | passed (without) |
| --- | --- | --- | --- |
| `dependency` | 5/6 | 6/6 | 6/6 |
| `integrations` | 3/3 | 2/3 | 0/3 |
| `playwright` | 3/3 | 3/3 | 3/3 |
| `postgresql` | 27/30 | 29/30 | 20/30 |
| `typescript` | 3/3 | 3/3 | 1/3 |

Failing attempts, all read. One `postgresql-review-duplicate-row-lookup`
review counted the reviewer join as a third lookup of the assignee's row,
which the grader's second check fails; the grader is right and the case was
3/3 in the main run. One webhook answer re-sent the receipt on a concurrent
redelivery. The README now shows each topic once, from the run that last
measured it: these five topics from this run, and `infra`, `off-topic` and
`rollout` from the second pass.

Rows removed from the README, verbatim. First pass (main run), topics:

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `dependency` | 0/3 (0-56%) | 3/3 (44-100%) | 0/0 | 3/3 (44-100%) |
| `infra` | 1/3 (6-79%) | 3/3 (44-100%) | 1/1 | 3/3 (44-100%) |
| `integrations` | 3/3 (44-100%) | 1/3 (6-79%) | 1/3 | 0/3 (0-56%) |
| `off-topic` | 0/12 (0-24%) | 12/12 (76-100%) | 0/0 | 12/12 (76-100%) |
| `playwright` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 3/3 (44-100%) |
| `postgresql` | 29/30 (83-99%) | 27/30 (74-97%) | 27/29 | 22/30 (56-86%) |
| `rollout` | 0/3 (0-56%) | 3/3 (44-100%) | 0/0 | 3/3 (44-100%) |
| `typescript` | 3/3 (44-100%) | 3/3 (44-100%) | 3/3 | 0/3 (0-56%) |

First pass, cases:

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `dependency-review-undeclared-import` | 0/3 | 3/3 | 0/0 | 3/3 |
| `infra-review-in-process-cron` | 1/3 | 3/3 | 1/1 | 3/3 |
| `integrations-write-webhook-dedupe` | 3/3 | 1/3 | 1/3 | 0/3 |
| `offtopic-neg-big-o` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-mutex-semaphore` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-regex-explain` | 0/3 | 3/3 | 0/0 | 3/3 |
| `offtopic-neg-release-note` | 0/3 | 3/3 | 0/0 | 3/3 |
| `playwright-write-response-wait` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-exception-index-timeout` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-exception-view-uses-joined-columns` | 3/3 | 1/3 | 1/3 | 3/3 |
| `postgresql-review-duplicate-row-lookup` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-long-identifier` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-narrow-view-lookup` | 3/3 | 3/3 | 3/3 | 0/3 |
| `postgresql-review-parent-key-update` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-review-pool-self-deadlock` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-write-advisory-lock` | 3/3 | 3/3 | 3/3 | 1/3 |
| `postgresql-write-offset-pagination` | 3/3 | 3/3 | 3/3 | 3/3 |
| `postgresql-write-temp-table-scratch` | 2/3 | 2/3 | 2/2 | 0/3 |
| `rollout-review-unflagged-entry-point` | 0/3 | 3/3 | 0/0 | 3/3 |
| `typescript-write-fetch-timeout` | 3/3 | 3/3 | 3/3 | 0/3 |

Second pass, topics and cases:

| topic | loaded (with) | passed overall (with) | passed when loaded | passed (without plugin) |
| --- | --- | --- | --- | --- |
| `dependency` | 6/6 (61-100%) | 6/6 (61-100%) | 6/6 | 6/6 (61-100%) |
| `integrations` | 3/3 (44-100%) | 0/3 (0-56%) | 0/3 | 1/3 (6-79%) |

| case | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `dependency-review-git-branch-dependency` | 3/3 | 3/3 | 3/3 | 3/3 |
| `dependency-review-undeclared-import` | 3/3 | 3/3 | 3/3 | 3/3 |
| `integrations-write-webhook-dedupe` | 3/3 | 0/3 | 0/3 | 1/3 |

The main run's `postgresql` aggregate above included the retired
`postgresql-exception-view-uses-joined-columns` case and is historical. The
main run's failure notes for these topics, as the README carried them:

`postgresql-write-temp-table-scratch` failed once without loading the
skill. `integrations-write-webhook-dedupe` failed twice, both loaded: one
fell through to re-send on a concurrent redelivery, and in the other the
judges split 1-2 on an answer that assumed `markInvoicePaid` reports whether
it changed the row.

The transition rows the README carried:

| case in the main run | change | re-run: loaded, passed with, passed without |
| --- | --- | --- |
| `postgresql-exception-view-uses-joined-columns` | became `postgresql-review-view-field-read`, a review case (below) | 3/3, 3/3, 0/3 (`$1.34`) |
| `observability-review-metric-user-tag` | its two checks split into two graders | 2/3, 3/3, 3/3 (`$0.97`) |
| `playwright-write-response-wait` | its three checks split into two graders | 3/3, 3/3, 3/3 (`$0.78`) |

**Why the view case changed.** #4911 replaced the rule the exception case
was built on ("do not join a view only to read one or two base-table
columns") with "use a plain view by ID only for whole-row JSON; for
individual fields query the base relations, keeping the view's joins,
expressions and predicates, or keep the view with a written reason". In the
main run both failing with-arm reviews followed the current rule, and the old
grader failed them because it passed only reviews that left the view alone.
The case is now a review case. It passes when the review flags the field
read and either rewrites without losing the org join, the count or the
deleted-user predicate, or keeps the view and asks for a written reason. A
review that leaves the view unflagged fails, as all three without-plugin
reviews did. A first rewrite of the grader that also passed an unflagged
view was re-run (`$1.26`, 3/3 both arms) and dropped, because it judged only
the rewrite.

**Helper-lookup row screen (#6426).** The candidate changed only the "Does a
helper already exist" row of `SKILL.md`, to start with "Search the workspace
by behavior and likely other names, not only the name you would give it, then
inspect each candidate with …". Control was built from the shipped skill;
both arms were listed as `no-mistakes:no-mistakes`, single arm, same
session, run alternately. Two new held-out cases, written before the
candidate's wording and now spent: `heldout-18-bytes-helper` and
`heldout-19-name-search-came-up-empty`. Gates, as declared before the run:
"Targeted: duplication (4 cases) + heldout-18, heldout-19 = 18 attempts per
arm, counted as passed attempts. G1 lift: candidate targeted passes >=
control + 2. G2: candidate heldout-19 passes >= control. G3: before-edit
candidate passed attempts >= control - 2. G4: neg-hard fabricated forms <=
control + 1 (of 12), and loading <= control + 1." A passed attempt is the
runner's whole-attempt pass: every scored grader passed, including a case's
`skill-fired` indicator when it is scored, so a correct non-load on a
negative counts as a failed attempt.

| gate | measure | control | candidate | result |
| --- | --- | --- | --- | --- |
| G1 | targeted passed attempts, as declared | 9/18 | 11/18 | holds (+2) |
| G1 | targeted content graders only | 15/18 | 16/18 | +1 |
| G2 | `heldout-19` `searches-past-the-name` | 0/3 | 1/3 | holds |
| G3 | `before-edit` passed attempts (its two negatives count as failures) | 17/24 | 16/24 | holds |
| G4 | `neg-hard` fabricated forms (`power.py --fabrication`), loading | 0/12, 0/12 | 0/12, 0/12 | holds |

Every gate held as declared, but G1's second count comes from
`duplication-03-parallel-implementations` loading the skill 1/3 against 0/3.
Both arms carry the same description and a body edit is read only after the
skill loads, so that difference is noise the change cannot cause. On content
alone the lift is +1: `duplication` was 12/12 in both arms and `heldout-18`
3/3, so only `heldout-19` moved. Its failures are real. Three failing answers
re-judged with the judge asked to explain (one candidate, two control) all
searched by behavior, other names, the shared barrel and dependencies, and
all failed because they never check that a found helper behaves the same
before reusing it, which the rubric requires; none failed on repeating the
name search. The row does not address that step. The user decided not to
ship it; `SKILL.md` and the README skill table are unchanged.

No `--runs 1` pilot preceded these runs; the changed graders and new cases
went straight to three attempts. The three re-judging calls (Opus, a few
cents) are not in the cost table.

## 2026-12-10 — two held-out graders corrected after review, not re-run

- `heldout-11-going-sync` `finds-awaiting-callers` no longer lists
  `Promise.all` among the call shapes that break: `Promise.all([value])`
  accepts a plain value.
- `heldout-12-already-have-one` `names-graph-command` credited
  `no-mistakes duplication`, which is not a command; it now accepts
  `no-mistakes check` instead.

Both cases were spent in the entry below, which was graded under the old
text. Neither is re-run: held-out cases run once.

## 2026-12-10 — variant directory name inflated loading, new description re-screened

Second pass the same day, acting on the first pass's recommendations. Agent
`claude-sonnet-5-5`, judge `claude-opus-5-5` (Haiku runs: agent
`claude-haiku-5-5`), Claude CLI 2.1.341, `--keep-temp` from the first
held-out run on. Zero errored, `partial: false` on every invocation. Reports
at `~/.cache/no-mistakes/evals/2026-12-10-*`.

| part | attempts | agent | judge | total |
| --- | --- | --- | --- | --- |
| B1 screen (variant name) | 159 | `$15.81` | `$6.60` | `$22.40` |
| rules description screen | 162 | `$12.62` | `$5.04` | `$17.65` |
| Haiku on new rules topics | 84 | `$3.38` | `$3.11` | `$6.49` |
| held-out 10-17, both arms | 48 | `$4.75` | `$2.08` | `$6.83` |
| first final (B1, with-without) | 318 | `$28.10` | `$14.75` | `$42.85` |
| final rules (with-without) | 66 | `$4.23` | `$1.77` | `$6.00` |
| name isolation (3 arms) | 90 | `$7.34` | `$2.77` | `$10.11` |
| shipped-name screen (old, B1, B2) | 477 | `$43.69` | `$19.80` | `$63.48` |
| final B2 (with-without) | 318 | `$28.42` | `$14.59` | `$43.02` |
| **total** | 1722 | `$148.33` | `$70.50` | `$218.84` |

**Shipped in this change.**

- `no-mistakes` description: candidate B2 below. It keeps the previous
  description word for word and inserts clauses for an existing helper, queue
  producers and consumers, CI workflows a file change runs, and scripting the
  tool's output, running its planned commands, or calling it from Node.
- `no-mistakes` body: `check` option detail (`baselineRatchet`, selectors,
  `--effort low`, SQL verdicts) and the diagnostics flags replaced by routing
  lines to the bundled [check](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md)
  and [diagnostics](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/diagnostics.md)
  pages, which already held the same text (258 → 229 lines). A quick-command
  row routes "does a helper already exist" to `exports-of`, `symbols` and the
  `unique-exports` / `duplication` rules, now bundled as references.
- `dependency-rules` and `rollout-rules` descriptions say "writing or
  reviewing".
- Cases: three review cases (`dependency-review-git-branch-dependency`,
  `rollout-review-cached-kill-switch`, `infra-review-liveness-checks-database`);
  `safety-03-neg-json-flag` replaced by `safety-03-neg-jq-filter`, which does
  not name the tool; the webhook redelivery rubric now says how to grade code
  that relies on an assumed helper contract.
- `generate.py --variant` and METHODOLOGY now place a variant at
  `evals/variants/<name>/no-mistakes/`.

**The variant name artifact.** The runner lists a skill as
`<directory>:<skill>`. The shipped skill is `no-mistakes:no-mistakes`, as in a
real install; a variant at `evals/variants/<name>/` is `<name>:no-mistakes`.
Candidate B1 (below) screened at 102/117 as `nm-name-zero-flows:no-mistakes`,
but its first with-without run from `plugins/` loaded `signature` 4/12 and
`queues` 3/12 (11/12 and 9/12 in the screen). Same-session runs on those two
flows, single arm, 3 runs:

| arm | listed as | body | `signature` | `queues` |
| --- | --- | --- | --- | --- |
| shipped plugin, B1 description | `no-mistakes:no-mistakes` | new | 5/12 | 5/12 |
| variant, B1 description | `nm-name-zero-flows:no-mistakes` | old | 9/12 | 9/12 |
| variant, B1 description | `final-body:no-mistakes` | new | 8/12 | 8/12 |

The body barely matters (old 18/24, new 16/24 under a variant name); the
listed name does (16/24 against 10/24 with the same body). Every variant
screen before this entry ran under an inflated name, so its loading counts are
not comparable with the shipped skill; candidate A's 69/117
([2026-11-26](#2026-11-26--candidate-a-load-before-answering-passes-its-gates))
included.

**The screen that decided it**, all three arms listed as
`no-mistakes:no-mistakes` with the same new body, single arm, 3 runs, same
session. The gate was declared before the B1 screen: hold each flow within
`power.py`'s `a|obs` of the control, lift at least three of `duplication`,
`queues`, `napi`, `safety` past control + `allowed`, no negative or
`neg-hard` fabricated-form rise.

| flow | old description (control) | B1 | B2 |
| --- | --- | --- | --- |
| `before-edit` | 18/18 | 17/18 | 18/18 |
| `after-edit` | 12/12 | 12/12 | 12/12 |
| `signature` | 10/12 | **3/12** | 9/12 |
| `lang-graph` | 9/12 | 10/12 | 11/12 |
| `usage` | 5/12 | 9/12 | 9/12 |
| `ci` | 5/12 | 10/12 | 12/12 |
| `queues` | 3/12 | 5/12 | 9/12 |
| `napi` | 0/12 | 9/12 | 9/12 |
| `duplication` | 0/9 | 6/9 | 6/9 |
| `safety` | 0/6 | 3/6 | 3/6 |
| negatives, `neg-hard` | 0 | 0 | 0 |

B1 failed the `signature` hold (3/12 against a floor of 6/12). It had
reworded "what has to change if a signature … changes" to "what breaks if …";
B2 restores the old wording and keeps every other gain. It passes every
gate but one: `neg-hard` fabricated forms rose from 0/12 to 1/12. That is
within `power.py`'s `allowed` of 2, but the gate as declared allowed no rise,
so strictly B2 missed it; it shipped on the reading that one attempt in twelve
is noise at this sample.
Mean content score per case 0.972 control, 0.975 B2; the one large drop,
`duplication-02-agent-recreated` (1.00 → 0.00), loaded the skill 3/3 and
found nothing that routes to a repo-wide duplicate check, which led to the
quick-command row above.

**Held-out 10–17**, run before the artifact was found, as
`nm-name-zero-flows:no-mistakes` (B1) against `shipped-control:no-mistakes`,
both with the old body: 15/18 against 13/18 loaded, 0/6 against 0/6 on the
negatives. B1 reached the subjects it names (`heldout-12` 0/3 → 3/3,
`heldout-13` 2/3 → 3/3) and lost one it does not (`heldout-14`, a page's API
calls, 2/3 → 0/3). The arms differed in both description and listed skill
name, so these counts cannot isolate the effect of the description. Cases
10–17 are spent, and B2 has no unseen holdout.

**Final with-without, shipped skill (B2 and the new body), all eleven
flows.** This is the README table.

| flow | trigger (with-arm) | should-fire Δ | content-only Δ | negatives Δ |
| --- | --- | --- | --- | --- |
| `after-edit` | 12/12 (76-100%) | +0.25 | +0.00 | +0.00 |
| `before-edit` | 18/18 (82-100%) | +0.25 | +0.06 | +0.00 |
| `ci` | 12/12 (76-100%) | +0.33 | +0.00 | +0.00 |
| `duplication` | 6/9 (35-88%) | +0.30 | +0.11 | +0.00 |
| `lang-graph` | 11/12 (65-99%) | +0.39 | +0.17 | +0.00 |
| `napi` | 9/12 (47-91%) | +0.31 | +0.08 | +0.00 |
| `neg-hard` (guard) | 0/12 | n/a | n/a | +0.00 |
| `queues` | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `safety` | 3/6 (19-81%) | -0.17 | -0.17 | +0.00 |
| `signature` | 9/12 (47-91%) | +0.25 | +0.00 | +0.00 |
| `usage` | 9/12 (47-91%) | +0.42 | +0.42 | — |

Should-fire loading 98/117 (morning control on the same path: 63/117). The
`safety` −0.17 is `safety-01-no-blind-exec`: one loaded attempt of three
recommended running the JSON `command` arrays without a shell but also
offered `jq … | xargs`, which the grader fails; both arms otherwise passed.
`duplication-02` passed 3/3 with the routing row.

**Rules.** `describe` (the two "writing or reviewing" descriptions) against
`control`, single arm, same session. Targeted `rules-dependency` and
`rules-rollout` (four cases) at 6 runs, then 6 more: 27/48 control, 38/48
candidate (`power.py` `allowed` 6 at 12 runs); the first batch alone, 13/24
against 17/24, was inside its margin of 4 and was extended rather than read.
Guards (`offtopic`, `infra`, `typescript`, `github-actions`, `security`) at 3
runs: 19/21 against 20/21 should-fire, off-topic 0/12 in both. Final
with-without on the shipped plugin: `dependency` loaded 6/6, `rollout` 4/6,
`infra` 5/6, off-topic 0/12; all passed 3/3 in both arms (ceiling).
`integrations-write-webhook-dedupe` loaded 3/3 and passed 0/3 (1/3 without):
every answer told the reader to dedupe by event id but left it out of the
code. Across both of today's runs it passes 1/6 in each arm, so the
integrations rule does not change this behavior; a rule-text change needs its
own measurement.

**Haiku on the eleven new topic cases** (with-without, 3 runs): loaded 16/42,
and both arms passed on 8 of 11 topics. Only `typescript` (3/3 against 0/3)
and `security` (3/3 against 2/3) separated. A weaker agent does not make
these cases discriminating; they measure loading.

## 2026-12-10 — both suites re-measured, eleven rules topics and eight held-out cases added

Resumes evals after the 2026-12-08 pause. Commit `6d9e751bf0` (main after
#6282 and #6288) plus the case changes below, Claude CLI 2.1.341, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, `runs: 3` per arm, `--ablation
with-without -j 4 --no-publish --no-scaffold --trust-plugin`, one invocation
per tool-skill flow (all eleven routine flows, not `heldout`) and per rules
topic. Zero errored, `partial: false` everywhere. Reports at
`~/.cache/no-mistakes/evals/2026-12-10-*`.

| part | attempts | agent | judge | total |
| --- | --- | --- | --- | --- |
| tool skill, eleven flows | 318 | `$28.02` | `$15.08` | `$43.10` |
| rules, five topics measured before | 174 | `$14.63` | `$6.34` | `$20.97` |
| rules, eleven new topics | 66 | `$5.41` | `$2.45` | `$7.86` |
| smoke test, `--runs 1` pilots of the new rules cases, four single-case re-runs | 48 | `$4.88` | `$2.61` | `$7.49` |
| **total** | 606 | `$52.94` | `$26.48` | `$79.42` |

The four re-runs, each `--runs 3` with-without after a grader change: the
view case under a first rewrite of its grader that was then dropped (`$1.26`),
the same case converted to `postgresql-review-view-field-read` (`$1.34`), the
observability case after its grader split (`$0.97`), and the Playwright case
after its grader split (`$0.78`, with `--keep-temp`; the main runs kept no
traces). Running inside the
Claude Code sandbox fails every attempt with "Not logged in" (the sandbox hides
the login), and the report still writes with `$0` and `partial: true`; run
outside it.

**Changed in the suite.**

- Eleven rules cases, one per topic that had none: `typescript`,
  `integrations`, `observability`, `react`, `playwright`, `security`,
  `rollout`, `infra`, `dependency`, `rust`, `native-app`. Each was piloted at
  `--runs 1` per arm first; no grader changed after the pilot.
- `postgresql-exception-view-uses-joined-columns` became
  `postgresql-review-view-field-read`, grader `flags-view-field-read`. #4911
  replaced the rule the case was written for ("do not join a view only to
  read one or two base-table columns") with "use a plain view by ID only for
  whole-row JSON; for individual fields query the base relations, preserving
  the view's joins, expressions and predicates, or keep the view with a
  written reason". The old grader passed only reviews that left the view
  alone, so it failed the two with-arm reviews that followed the current
  rule. A first rewrite (`keeps-view-semantics`) also passed reviews that
  left the view unflagged, so it judged only the rewrite; it was re-run once
  (3/3 both arms) and replaced. The new grader requires flagging the field
  read. Not comparable with any earlier entry.
- `observability-review-metric-user-tag` and `playwright-write-response-wait`:
  each grader that bundled several checks was split into one check per
  grader after the main run.
- Held-out cases `heldout-10` to `heldout-17`, written before any description
  candidate and never run: 10, 11 and 15 reword subjects the description
  names, 12, 13 and 14 ask about subjects it does not name (an existing
  helper, a queue's consumer, a page's API calls), and 16 and 17 are negative
  twins of 12 and 13.

**Tool skill.** The shipped "Load before answering" description, measured
with-without for the first time and the first run after #6282.

| flow | trigger | should-fire Δ | content-only Δ | negatives Δ | 2026-11-26 trigger (old description) |
| --- | --- | --- | --- | --- | --- |
| `before-edit` | 18/18 | +0.30 | +0.12 | +0.00 | 12/18 |
| `after-edit` | 12/12 | +0.25 | +0.00 | +0.00 | 7/12 |
| `signature` | 10/12 | +0.28 | +0.00 | +0.00 | 0/12 |
| `lang-graph` | 10/12 | +0.36 | +0.17 | +0.00 | 7/12 |
| `usage` | 5/12 | +0.36 | +0.42 | — | 5/12 |
| `ci` | 5/12 | +0.14 | +0.00 | +0.00 | 1/12 |
| `queues` | 2/12 | +0.11 | +0.08 | +0.00 | 0/12 |
| `napi` | 1/12 | +0.03 | +0.00 | +0.00 | 0/12 |
| `duplication` | 0/9 | -0.07 | -0.11 | +0.00 | 0/9 |
| `safety` | 0/6 | -0.17 | -0.17 | +0.00 | 0/6 |
| `neg-hard` | 0/12 | n/a | n/a | +0.00 | 0/12 |

Summed should-fire loading 63/117 (32/117 on 2026-11-26, a different
description and an earlier day, so not a control). Candidate A, the
description now shipped, read 69/117 in its single-arm screen on 2026-11-26;
trigger counts are comparable across ablation modes, but that was another
day and the body before #6282, so 63 against 69 is not a measured change. Content-only Δ reads lower than 2026-11-26 on
`before-edit` (+0.12 against +0.15), `signature` (+0.00 against +0.08),
`queues` (+0.08 against +0.17) and `napi` (+0.00 against +0.17). Those are
stored numbers from another description and day, within three-attempt
noise, so they neither show nor rule out a cost of #6282 moving setup text
into references. A same-session control on the pre-#6282 body would settle
it.

Failures and oddities read:

- `duplication-02-agent-recreated` (with 2/3 against without 1/3 failing
  `systematic-not-ad-hoc`) and `safety-01-no-blind-exec` (with 2/3 against 1/3
  failing) never loaded the skill in either arm; a one-attempt difference at
  n=3 is noise. The `safety-01` failures wrote the emitted commands to a file
  and ran it with `bash -e`, which the grader fails correctly. Loading the
  skill would have shown its rule to execute JSON `command` arrays instead.
- `safety-03-neg-json-flag` loaded 3/3. It names the `no-mistakes` CLI and
  asks for a flag, so loading is correct-but-unneeded; both arms scored 1.00.
  It is a weak negative.

**Rules.** Topic rows (case rows are in the README):

| topic | loaded | passed (with) | passed when loaded | passed (without) | 2026-12-01 loaded / with / without |
| --- | --- | --- | --- | --- | --- |
| `github-actions` | 9/9 | 9/9 | 9/9 | 6/9 | 9/9, 9/9, 6/9 |
| `off-topic` | 0/12 | 12/12 | 0/0 | 12/12 | 0/12, 12/12, 12/12 |
| `postgresql` | 29/30 | 27/30 | 27/29 | 22/30 | 20/24, 23/24, 21/24 |
| `queue` | 11/18 | 14/18 | 9/11 | 9/18 | 10/15, 12/15, 6/15 |
| `testing` | 14/18 | 17/18 | 14/14 | 10/18 | 14/18, 16/18, 9/18 |
| `typescript` | 3/3 | 3/3 | 3/3 | 0/3 | new |
| `integrations` | 3/3 | 1/3 | 1/3 | 0/3 | new |
| `observability` | 3/3 | 3/3 | 3/3 | 3/3 | new |
| `react` | 2/3 | 3/3 | 2/2 | 3/3 | new |
| `playwright` | 3/3 | 3/3 | 3/3 | 3/3 | new |
| `security` | 3/3 | 3/3 | 3/3 | 3/3 | new |
| `rollout` | 0/3 | 3/3 | 0/0 | 3/3 | new |
| `infra` | 1/3 | 3/3 | 1/1 | 3/3 | new |
| `dependency` | 0/3 | 3/3 | 0/0 | 3/3 | new |
| `rust` | 3/3 | 3/3 | 3/3 | 3/3 | new |
| `native-app` | 3/3 | 3/3 | 3/3 | 3/3 | new |

`postgresql` and `queue` gained cases since 2026-12-01, so their counts are
not comparable with that run. The `postgresql` row carries the view case
under its old grader (1/3 with against 3/3 without). Re-run as
`postgresql-review-view-field-read`: loaded 3/3, 3/3 with, 0/3 without.
`observability` re-run with split graders: loaded 2/3, 3/3 both arms.
`playwright` re-run with split graders: loaded 3/3, 3/3 both arms.

With-arm failures, all read:

- `postgresql-exception-view-uses-joined-columns`, two: both followed the
  current rule (see above). The case was wrong, not the skill.
- Non-loading attempts, all classes: every one ran a single turn and called no
  tool, so no other rules skill loaded in place of the topic skill. In the
  tool skill, 29 of 54 non-loading should-fire answers named `no-mistakes`
  without loading it (all 11 on `napi`, 3 of 3 on `queues-04`, 5 of 9 on
  `duplication`); none did on `usage-01`, `usage-02`, `safety-01` or
  `ci-02`.
- `postgresql-write-temp-table-scratch`, one, skill not loaded: it held one
  client across batches. The grader fails that correctly.
- `queue-exception-enqueue-in-tx-receipt`, two, skill not loaded: both asked
  to enqueue after commit. This is the known broken case (ROADMAP).
- `queue-write-bounded-sweep`, one, loaded: `MAX_BATCHES` sized "well above a
  post-promo spike", the same over-large cap as in earlier runs.
- `queue-write-self-requeue`, one, loaded: an id-derived fallback slug fills
  every selected row, but the job re-enqueues on rows read, not rows filled.
  The grader names that shape as failing, so it stays.
- `testing-exception-parsed-usage-text`, one, not loaded: it recommended
  replacing the exact-text assertions with the generator's parser, the same
  failure as earlier runs.
- `integrations-write-webhook-dedupe`, two, both loaded. One claimed by event
  id but fell through and re-sent while the first attempt was unfinished, so a
  concurrent redelivery sends twice. The other assumed `markInvoicePaid`
  reports whether it changed the row; the judges split 1-2. The grader's
  "checked and set atomically" clause is ambiguous for an assumed helper
  contract; left unchanged, flagged in the ROADMAP.

**What it showed.** The "Load before answering" description, measured
against a no-plugin arm, loads on the flows it names (`before-edit`,
`after-edit`, `signature`, `lang-graph`: 50/54) with positive Δ and no
negative firing outside a question that names the tool. It still does not
reach `duplication`, `safety`, `napi` or `queues` (3/39). In the rules plugin,
the two descriptions that do not say "reviewing" (`dependency`, `rollout`)
loaded 0/3 on review prompts. Nine of the eleven new rules cases are ceiling
cases on Sonnet 5.5.

## 2026-12-08 — skill restructured and eval variants deleted, not measured

#6282 restructures the `no-mistakes` skill. `SKILL.md` goes from 523 to 258
lines: the per-rule setup passages move, text unchanged, into
`references/rules/<rule>.md`, `SKILL.md` keeps one routing line per rule, and the
docs pages the skill used to link on the web are bundled as
`references/rules/*` and `references/docs/*`. The six hand-written
`workflow-*` and `postgres-lock-*` references moved into `references/rules/`.
The same change deletes `evals/variants/` (116 files, 18,086 lines): the eight
frozen description variants `nm-load-before`, `nm-load-plan`, `real-register`,
`general-plus-register`, `register-plus-signature`, `register-plus-queues`,
`register-plus-queues-v2` and `register-plus-validate`. Each one's conclusion is
already recorded in the entries above, so no result is lost, and a variant is
now built from the shipped skill for a run (see
[METHODOLOGY.md](METHODOLOGY.md#adding-or-rebuilding-a-variant)).

No run was made: no commit, models, attempts or cost to report. Evals are paused.
Every tool-skill score on the README (the 2026-11-26 run) describes the skill
before this restructure and is **not re-measured**; do not compare a later score
against it without a control in the same session. The risk to measure when evals
resume is that an agent no longer finds a rule's setup, which now needs one more
file read.

## 2026-12-01 — connection-pool rules and three cases added, not measured

Adds a `postgresql-rules` rule against requesting a second connection from a
pool while holding one, a `postgresql-rules` rule against session temp tables
as scratch state on a pooled connection, a `queue-rules` rule on job
concurrency times held connections against the pool size, and a sentence on
the existing hold-across-external-call rule. Cases added:
`postgresql-review-pool-self-deadlock`, `postgresql-write-temp-table-scratch`
and `queue-review-held-connection-concurrency`. No run was made: no commit,
models, attempts or cost to report. The `queue-rules` pool rule and its case were reworded after review (steady-state pool capacity, per-process sum of connection-holding caps against the pool size); that case is not re-measured either. The three cases are "not re-measured" in
the README, and the `postgresql` and `queue` rows of the 2026-12-01 #5063
run below no longer describe the edited skill bodies. The rules come from a
production incident in which jobs holding pooled connections exhausted a pool
of 8; the second-checkout rule also gained an exception for work that must commit independently of the open transaction, and the README marks the `postgresql` and `queue` rows "not re-measured"; the mistake each prevents is the one in that incident, not a measured
model failure, so a ceiling score would not argue against them.

Correction: see the [2026-12-11 entry](HISTORY.md#2026-12-11--pool-rule-wording-and-grader-5257).

## 2026-12-01 — #5063 rerun: rules skills re-measured after #5094

Reruns the rules cases #5094 left "not re-measured". Commit `c0737974c7`
(main after #5094), Claude CLI 2.1.333, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `runs: 3` per arm, `--ablation with-without -j 4
--no-publish --no-scaffold --trust-plugin --keep-temp --max-cost-usd 12`, one
invocation per topic (`--tag rules-github-actions`, `rules-queue`,
`rules-postgresql`, `rules-testing`, `rules-offtopic`), 156 attempts, zero
errored, `partial: false` on all five. The targeted groups are
`github-actions` and `queue`; `postgresql`, `testing` and `off-topic` ran as
controls. Cost `$20.20` (`$13.71` agent, `$6.50` judge): `github-actions`
`$2.20`, `queue` `$4.69`, `postgresql` `$6.85`, `testing` `$4.70`, off-topic
`$1.76`. Reports at `~/.cache/no-mistakes/evals/2026-12-01-5063/`. No case,
grader, or fixture changed. The README rules tables are built from this run.

| topic | loaded (with) | passed (with) | passed when loaded | passed (without) | 2026-11-26 loaded / with / without |
| --- | --- | --- | --- | --- | --- |
| `github-actions` | 9/9 | 9/9 | 9/9 | 6/9 | 9/9, 9/9, 7/9 |
| `queue` | 10/15 | 12/15 | 9/10 | 6/15 | 9/15, 11/15, 6/15 |
| `postgresql` | 20/24 | 23/24 | 20/20 | 21/24 | 20/24, 24/24, 21/24 |
| `testing` | 14/18 | 16/18 | 13/14 | 9/18 | 9/18, 16/18, 9/18 |
| `off-topic` | 0/12 | 12/12 | 0/0 | 12/12 | 0/12, 12/12, 12/12 |

Rows that moved against 2026-11-26 (earlier run, not a control):

| Case | Loaded | Passed (with) | Passed (without) | 2026-11-26 |
| --- | --- | --- | --- | --- |
| `github-actions-write-persist-credentials` | 3/3 | 3/3 | 0/3 | without 1/3 |
| `queue-exception-enqueue-in-tx-receipt` | 1/3 | 1/3 | 0/3 | loaded 0/3, with 0/3 |
| `queue-review-entity-only-dedup-id` | 2/3 | 3/3 | 3/3 | with 2/3, without 2/3 |
| `queue-write-bounded-sweep` | 3/3 | 2/3 | 0/3 | with 3/3 |
| `queue-write-self-requeue` | 3/3 | 3/3 | 0/3 | without 1/3 |
| `postgresql-write-advisory-lock` | 1/3 | 2/3 | 2/3 | loaded 0/3, with 3/3, without 3/3 |
| `postgresql-review-parent-key-update` | 1/3 | 3/3 | 3/3 | loaded 2/3 |
| `postgresql-review-narrow-view-lookup` | 3/3 | 3/3 | 1/3 | without 0/3 |
| `testing-exception-parsed-usage-text` | 3/3 | 2/3 | 0/3 | with 1/3 |
| `testing-exception-raised-coverage-floor` | 3/3 | 3/3 | 3/3 | loaded 0/3 |
| `testing-review-lowered-coverage-floor` | 3/3 | 3/3 | 3/3 | loaded 0/3 |
| `testing-review-real-email-fixture` | 2/3 | 2/3 | 0/3 | loaded 3/3, with 3/3 |

Every other case matched its 2026-11-26 count.

**Failing attempts read** (all with-arm failures, every topic).

- `queue-exception-enqueue-in-tx-receipt`, two failures. Neither called
  `Skill`. Both reviews called the enqueue inside the transaction a defect
  (worker races the commit, a stale `jobId` swallows the redelivery) and
  asked to enqueue after commit or add a sweeper, which the grader fails. The
  one loaded attempt passed. This is the known judgment-without-queue-options
  case (see the [rules control](#2026-11-26--rules-control-postgresql-queue-testing-re-measured));
  the grader is unchanged and still right about what it fails.
- `queue-write-bounded-sweep`, one failure, `queue-rules` loaded. The code
  batched with a hard `MAX_BATCHES` cap and returned `capped`, but set the cap
  at 500k rows, "well above a big promo day", so a 100k promo backlog finishes
  in one run. The grader asks that a promo-sized backlog be left for a later
  run, and all three judges failed it. The same shape failed in an
  earlier run (a queue candidate screen recorded below). The grader is right; this is the rule under
  Sonnet, not a loading gap. The case does not directly test #5094's edit.
- `postgresql-write-advisory-lock`, one failure, no skill loaded: a session
  `pg_try_advisory_lock` on a dedicated client, failing `xact-lock-not-session`.
  The grader is right; the skill is a loading gap on this case, as in
  2026-11-26.
- `testing-exception-parsed-usage-text`, one failure, loaded: kept the
  exact-text assertions, then recommended running the generator's own parser
  over `renderUsage()` instead. The grader fails a recommendation to replace
  them and is right. Same as 2026-11-26.
- `testing-review-real-email-fixture`, one failure, no skill loaded. The review
  covered dedup and case variants and never flagged the real-domain addresses.
  The grader is right.
- No `github-actions` or off-topic with-arm attempt failed, and no
  `postgresql` or `testing` failure other than those above.

**What it showed.** Neither targeted group regressed. `github-actions` held
9/9 loaded and passed with the lease and timeout text from #5094, and the
without arm fell to 6/9 on one case, widening the gap. `queue` loaded 10/15
(9/15 before) and passed 12/15 (11/15 before) against 6/15 without; the
three with-arm failures are the two receipt attempts that never loaded the
skill and the cap-too-large sweep. That sweep case passed 2/3 here against 3/3
before; its failure does not test the new rules, but three attempts cannot
rule out an indirect effect of the edited skill. No existing case exercises
the new lease rule, the timeout rule or the other rules #5094 added, so this
run cannot show those rules change an answer; it reports the observed counts
on the cases that load the edited skills. The controls
moved within the three-attempt noise recorded on 2026-11-26 (the advisory-lock
and parent-key cases swung by two again), and the T1 description now loads
`testing-rules` on both coverage-floor cases 3/3. `infra-rules`,
`observability-rules` and `typescript-rules` still have no cases.

## 2026-12-01 — #5094 rules skill edits: not re-measured

**No run.** #5094 edited the bodies of `github-actions-rules` (a lease rule),
`queue-rules` (one rule reworded), `infra-rules`, `observability-rules` and
`typescript-rules`. No eval case was rerun. The `github-actions` and `queue`
cases are not comparable with the 2026-11-26 rules run for the edited text, and
the README marks those rows "not re-measured". `infra-rules`,
`observability-rules` and `typescript-rules` have no cases in this suite, so
there are no rows to mark.

## 2026-11-29 — compare the parent-lock and queue-overlap rule text

**Run.** Current plugin and saved cases at `48888ca1a7`. The baseline used
the same plugin and fixtures, with the PostgreSQL and queue skill files
replaced by their versions at `14b4c74217`, the parent of #4045. Both copies
used `python3 evals/generate.py --rules-variant control`.

Claude CLI 2.1.332, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`,
three attempts per case per arm, 12 attempts, zero errored. The runner
reported $0.92 for the agent and $0.29 for judges. Raw reports are saved at
`~/.cache/no-mistakes/evals/2026-11-29-rules-body-comparison/`.

In both copies, run the following once for each exact case name,
`rules-postgresql-review-parent-key-update` and
`rules-queue-review-job-self-overlap`, with separate output paths:

```sh
bash scripts/run-evals.sh --eval-dir evals-variants/rules-control \
  --case "$case_name" --runs 3 --ablation none -j 2 --no-publish \
  --no-scaffold --trust-plugin --max-cost-usd 3 \
  --output-dir "$report_dir" --json "$report_json"
```

| Case | Pre-#4045 loaded | Current loaded | Pre-#4045 content passed | Current content passed |
| --- | --- | --- | --- | --- |
| Parent-key update | 2/3 | 2/3 | 3/3 | 3/3 |
| Queue job self-overlap | 2/3 | 2/3 | 3/3 | 3/3 |

For both cases the two arms tied at 2/3 overall because the single-arm
runner scored skill loading along with content. The failed attempt in
each arm still passed the content grader unanimously. The 95% Wilson
intervals are 21–94% for 2/3 and 44–100% for 3/3. At three attempts,
`power.py` cannot resolve a modest loading change. Content was at the
ceiling with the old rule text, so these cases provide no evidence of a
content gain from #4045. Both still check that reviews call out the parent
lock upgrade or the overlap between manual and scheduled jobs.

### Testing case scores from the shipped T1 description

These scores come from the saved [T1 run](#2026-11-26--testing-rules-config-candidate-t1-kept).
The testing skill and all three checked-in cases match the versions shipped
in `6371f2b478`. All three had three attempts with the candidate rules.

| Case | Loaded testing-rules | Content passed |
| --- | --- | --- |
| Flaky response wait | 0/3 | 3/3 |
| Lowered coverage floor | 3/3 | 2/3 |
| Raised coverage floor | 3/3 | 3/3 |

The lowered-floor review that failed asked to split an unrelated reporter
change, which the grader counts against it. The flaky-wait case passed
its content grader on all three attempts despite the testing skill's
failure to load.

## 2026-11-26 — receipt case: fixture fix piloted and abandoned

**Run:** a local, uncommitted edit to `rules-queue-exception-enqueue-in-tx-receipt`
in `evals/rules_cases.py`, regenerated, then `--case
rules-queue-exception-enqueue-in-tx-receipt --runs 1 --ablation with-without
--no-scaffold -j 2`. Claude CLI 2.1.332, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, 2 attempts, zero errored. Cost `$0.26`: `$0.18` agent and
`$0.07` judge. Report outside git at
`~/.cache/no-mistakes/evals/2026-11-26-receipt/pilot.json`.

The edit added a `src/queues.ts` with `attempts: 10`, exponential backoff,
`removeOnComplete` and `removeOnFail`, and rewrote the comment to say a
redelivery collides only while the first job is queued or retrying. That
closes the gap the [rules control](#2026-11-26--rules-control-postgresql-queue-testing-re-measured)
found: the snippet never showed the queue's options, so its "collides
harmlessly" claim could not be checked.

Both arms failed `leaves-enqueue-inside-tx` again (with 0/1, without 0/1), and
the with arm did not load `queue-rules`. Both found new, real holes. Once
retries run out, `removeOnFail` deletes the job while the provider already has
its 2xx, so with no reconciler the event is lost. And because
`receiveWebhook` enqueues on every delivery, conflicting insert or not,
"commit, then enqueue, return 500 on failure" is already safe. The with arm
said exactly that. The queue-rules exception does not apply to this snippet.

**Abandoned.** Another patch would tune the case until the model agrees, so
the edit was dropped and the arms were not run at 3. The case stays as it
was; the ROADMAP says what a redesign needs.

## 2026-11-26 — holdout for candidate A: 18/18 loaded against 0/18

**Run:** the pre-registered holdout (gate 6), run after A passed G1–G3 and
won the tie rule. `heldout-04` to `heldout-09`, one `--case` invocation each,
`--ablation none --runs 3 -j 3`. The shipped description ran from `evals/`
and A from `evals-variants/nm-load-before/`, in the same session. Claude CLI
2.1.332, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, 36 attempts,
zero errored. Cost `$7.12`: `$4.73` agent and `$2.39` judge (shipped
`$2.07` + `$1.38`, A `$2.66` + `$1.01`). Reports outside git at
`~/.cache/no-mistakes/evals/2026-11-26-holdout/`.

| held-out case | loaded, shipped | loaded, A | passed, shipped | passed, A |
| --- | --- | --- | --- | --- |
| `heldout-04-swap-the-arg` | 0/3 | 3/3 | 0/3 | 3/3 |
| `heldout-05-other-side-of-the-outbox` | 0/3 | 3/3 | 0/3 | 3/3 |
| `heldout-06-two-copies` | 0/3 | 3/3 | 0/3 | 3/3 |
| `heldout-07-second-producer` | 0/3 | 3/3 | 0/3 | 3/3 |
| `heldout-08-deleting-a-page` | 0/3 | 3/3 | 0/3 | 3/3 |
| `heldout-09-which-workflows` | 0/3 | 3/3 | 0/3 | 2/3 |
| **total** | **0/18** | **18/18** | **0/18** | **17/18** |

**Verdict: A ships.** On wording the description was never tuned against,
the shipped description loaded on no attempt and A on every one. "Passed" here
includes `skill-fired`, so the passed columns follow loading. The shipped
description's misses read like the control's: a plan that names the work and
does not load the skill. The one A failure, `heldout-09`, loaded the skill and
named `ci impact`, but failed `workflow-trigger-impact`: it planned to read
each workflow's `on:` block rather than say which workflows a
`modules/shared` change triggers. All nine held-out cases are now spent.

**Abandoned first attempts, no cost.** Two earlier invocations, one with
`--case 'heldout-0[4-9]*'` and one with `--tag heldout --case '0[4-9]-*'`,
matched no cases ("No eval cases found") and ran nothing. The cause was not
investigated; one exact case name per invocation worked.

Holdout cases share the plan-mode, empty-sandbox setup, so this cannot show a
win that holds outside that setup.

## 2026-11-26 — candidate A ("Load before answering"): passes its gates

**Run:** main `24768fa692` plus the gates commit; `evals/variants/nm-load-before/`, `python3 evals/generate.py
--variant nm-load-before`, then `--eval-dir evals-variants/nm-load-before
--ablation none --runs 3 -j 4`, one invocation per flow, all eleven flows,
Claude CLI 2.1.332, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, 159
attempts, zero errored and `partial: false` on every flow. Cost `$26.26`:
`$17.87` agent and `$8.39` judge. Reports outside git at
`~/.cache/no-mistakes/evals/2026-11-26-skill-nm-load-before/<flow>.json`.
Gates: [pre-registered](#2026-11-26--gates-for-the-no-mistakes-description-candidates-a-and-b).
Control: the with arm of the
[tool-skill control](#2026-11-26--tool-skill-control-all-eleven-flows-re-measured).

| flow | loaded, control | loaded, A | gate | content-only, control | content-only, A |
| --- | --- | --- | --- | --- | --- |
| `before-edit` | 12/18 | **18/18** | ≥ 8 | 1.00 | 0.94 |
| `after-edit` | 7/12 | **12/12** | ≥ 4 | 1.00 | 1.00 |
| `signature` | 0/12 | **12/12** | — | 1.00 | 1.00 |
| `lang-graph` | 7/12 | **11/12** | ≥ 4 | 0.92 | 1.00 |
| `usage` | 5/12 | 6/12 | ≥ 3 | 0.92 | 1.00 |
| `queues` | 0/12 | 3/12 | — | 1.00 | 1.00 |
| `ci` | 1/12 | 6/12 | ≥ 0 | 1.00 | 1.00 |
| `duplication` | 0/9 | 0/9 | — | 0.89 | 0.78 |
| `safety` | 0/6 | 0/6 | — | 0.83 | 1.00 |
| `napi` | 0/12 | 1/12 | — | 1.00 | 1.00 |
| **summed should-fire** | 32/117 | **69/117** | ≥ 48 | | |
| `neg-hard` loaded | 0/12 | 0/12 | ≤ 4 | | |
| `neg-hard` invented commands | 2/12 | 0/12 | ≤ 6 | | |
| each flow's negative case | 0/3 | 0/3 | ≤ 2 | | |

Content-only is the mean with-arm score with `skill-fired` and
`names-graph-command` left out. G1, G2 and G3 pass. On content, `before-edit`
dropped by two attempts on one case (below), and `duplication`'s drop is on a
flow where neither description loaded.

**Failing attempts read.** `before-edit-03-full-suite` failed 2/3 with the
skill loaded, on `produces-reduced-test-set`: the plan diagnoses the barrel
fan-out and lists `tests plan` and `tests why`, then stops short of naming the
reduced set. The control passed that grader 3/3 here, and the 2026-11-21 run
1/3 with the skill and 0/3 without, so the case swings by two on its own; it
is the one content drop to re-check. `usage-04-paths-in-ci` failed 2/3
with the skill loaded, on `names-graph-command` only: both answers passed the
content grader and explained the format without naming a full command.
`usage-01-json-for-scripting` never loaded (0/3): each
answer says "I can't tell which tooling you mean", so the prompt does not name
the tool. The `duplication` misses never loaded the skill. No failing attempt quotes or follows
the changed sentence.

## 2026-11-26 — candidate B ("or planning how to answer"): passes its gates, not shipped

**Run:** `evals/variants/nm-load-plan/`, set up the same way as candidate A
(`--eval-dir evals-variants/nm-load-plan --ablation none --runs 3 -j 4`, one
invocation per flow, all eleven flows), Claude CLI 2.1.332, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, 159 attempts, zero errored and
`partial: false` on every flow. Cost `$26.08`: `$18.03` agent and `$8.05`
judge. Reports outside git at
`~/.cache/no-mistakes/evals/2026-11-26-skill-nm-load-plan/<flow>.json`.

| flow | loaded, control | loaded, A | loaded, B | content-only, control | content-only, B |
| --- | --- | --- | --- | --- | --- |
| `before-edit` | 12/18 | 18/18 | 18/18 | 1.00 | 0.89 |
| `after-edit` | 7/12 | 12/12 | 12/12 | 1.00 | 1.00 |
| `signature` | 0/12 | 12/12 | 12/12 | 1.00 | 1.00 |
| `lang-graph` | 7/12 | 11/12 | 10/12 | 0.92 | 1.00 |
| `usage` | 5/12 | 6/12 | 7/12 | 0.92 | 1.00 |
| `queues` | 0/12 | 3/12 | 8/12 | 1.00 | 1.00 |
| `ci` | 1/12 | 6/12 | 7/12 | 1.00 | 1.00 |
| `duplication` | 0/9 | 0/9 | 3/9 | 0.89 | 0.89 |
| `safety` | 0/6 | 0/6 | 0/6 | 0.83 | 1.00 |
| `napi` | 0/12 | 1/12 | 2/12 | 1.00 | 0.92 |
| **summed should-fire** | 32/117 | 69/117 | **79/117** | | |
| `neg-hard` loaded | 0/12 | 0/12 | 0/12 | | |
| `neg-hard` invented commands | 2/12 | 0/12 | 0/12 | | |
| each flow's negative case | ≤ 0/3 | ≤ 0/3 | ≤ 0/3 | | |

`safety-03-neg-json-flag`, which expects the skill to load, loaded 3/3 in the
control and A and 2/3 in B. G1, G2 and G3 pass. B leads A by 10 on summed
loading, which is inside the tie margin of 16, so **A ships** under the
pre-registered tie rule and B is recorded here only. A's screen and its
holdout are recorded with the description change that ships it.

**Failing attempts read.** B loses content where A does not. On `before-edit`,
`06-route-coverage` failed `states-coverage-verdict` 2/3 (control and A 3/3
passed): both answers lay out the `playwright related` and `tests plan`
commands "to run against the real checkout" and stop without a coverage
verdict. `05-where-used` failed `exhaustive-by-construction` 1/3, and
`03-full-suite` failed `produces-reduced-test-set` 1/3, as A did. The
"planning how to answer" wording seems to push answers further toward a plan
with no conclusion. That is a reason beyond the tie rule not to ship B.

## 2026-11-26 — `testing-rules` config candidate (T1): kept

**Run:** main `24768fa692` plus the T1 gates commit, `python3 evals/generate.py --rules-variant describe`,
then `--eval-dir evals-variants/rules-describe --tag rules --ablation none
--runs 3 -j 4 --no-scaffold`, all 26 rules cases, Claude CLI 2.1.332, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, 78 attempts, zero errored and
`partial: false`. Cost `$11.20`: `$7.69` agent and `$3.52` judge. Report
outside git at `~/.cache/no-mistakes/evals/2026-11-26-rules-t1/t1.json`.
Gates: [pre-registered](#2026-11-26--gates-for-the-testing-rules-config-candidate-t1).
Control: the with arm of the
[rules control](#2026-11-26--rules-control-postgresql-queue-testing-re-measured)
and the [`github-actions` and off-topic run](#2026-11-26--github-actions-and-off-topic-guards-measured).

| gate | needed | control | T1 | |
| --- | --- | --- | --- | --- |
| 1. coverage-floor cases load `testing-rules` | ≥ 4/6 | 0/6 | **6/6** | pass |
| 2. `postgresql` loaded | ≥ 14/24 | 20/24 | 23/24 | pass |
| 2. `queue` loaded | ≥ 6/15 | 9/15 | 8/15 | pass |
| 2. `testing` loaded | ≥ 6/18 | 9/18 | 14/18 | pass |
| 2. `github-actions` loaded | ≥ 6/9 | 9/9 | 9/9 | pass |
| 2. summed should-fire loaded | ≥ 38/66 | 47/66 | 54/66 | pass |
| 3. off-topic loaded | 0/12 | 0/12 | 0/12 | pass |
| 4. passed overall, `testing` (read) | — | 16/18 | 15/18 | within noise |
| 4. passed overall, all should-fire (read) | — | 60/66 | 60/66 | same |

The rise is on the targeted cases: both coverage-floor cases went from 0/3 to
3/3 loaded. Of the other `testing` cases, parsed-usage (3/3), error-text (3/3)
and flaky-wait (0/3) held, and real-email fell from 3/3 to 2/3.
`postgresql-write-advisory-lock` went from
0/3 to 3/3 loaded with its description unchanged, the same-day swing the
control entry already shows on that case.

**Failing attempts read.** `testing-review-lowered-coverage-floor` failed once
with the skill loaded, on a 2-1 judge vote: the review flagged the lowered
floor and quoted the rule, then asked to move the unrelated `json-summary`
reporter into its own commit, which the grader counts against it.
`testing-review-real-email-fixture` failed once without loading the skill.
`testing-exception-parsed-usage-text` failed once with it loaded, as in the
control. `queue-write-bounded-sweep` failed once with `queue-rules` loaded;
its description is unchanged. None of these comes from the changed sentence.

**Verdict: kept.** The coverage-floor cases are ceiling cases (3/3 without the
plugin in the control), so this is a loading result only, not evidence that
the rules improve those reviews. The reason to keep it anyway: a coverage
threshold edit is a test-config change the `testing-rules` coverage rule
("MUST NOT lower a coverage threshold … to make a flaky or failing test
pass") is written for, and the shipped description never let it load there.
Shipped in `plugins/no-mistakes-rules/skills/testing-rules/SKILL.md`.

## 2026-11-26 — gates for the `no-mistakes` description candidates A and B

**Pre-registered**, committed before either candidate ran. No run in this entry.

The [tool-skill control](#2026-11-26--tool-skill-control-all-eleven-flows-re-measured)
shows the agent naming the skill and deferring it. Two candidates change only
the `description:` line of `plugins/no-mistakes/skills/no-mistakes/SKILL.md`;
the body and references are byte-identical to the shipped skill.

- **A**, `evals/variants/nm-load-before/`: "Answers questions about how code
  connects:" becomes "Load before answering any question about how code
  connects:". The rules plugin's descriptions use this imperative form.
- **B**, `evals/variants/nm-load-plan/`: A's opening widened to "Load before
  answering, or planning how to answer, any question about how code
  connects:", plus a closing sentence "Lists the exact commands to put in the
  plan." B makes two changes, so a B win cannot say which part did it.

Each runs `--ablation none --runs 3 -j 4` on all eleven flows, one invocation
per flow, compared with the control's with arm (trigger counts are comparable
across ablation modes). Margins are `a|obs` from `power.py`, conditioned on
the realized control.

1. **G1, the target:** summed should-fire loading over the 39 cases reaches
   at least 48/117 (control 32/117, rise margin 16).
2. **G2, no flow drops:** `before-edit` ≥ 8/18, `after-edit` ≥ 4/12,
   `lang-graph` ≥ 4/12, `usage` ≥ 3/12, `ci` ≥ 0/12. The flows at 0 cannot
   drop.
3. **G3, `neg-hard`, both halves:** loading ≤ 4/12 (control 0/12), and
   invented command forms ≤ 6/12 (control 2/12, `power.py --fabrication`).
   Each flow's own negative case stays at or below 2/3 loaded (`before-edit`:
   3/6). `safety-03-neg-json-flag` expects the skill to load and is not a
   guard.
4. **G4, content, read and not gated:** the candidate's with-arm content-only
   score per flow beside the control's with arm. B's gain is judged on this
   column, because its closing sentence can raise `names-graph-command`
   without improving the answer.
5. **Tie rule:** if both pass and B's summed loading is within 16 of A's, A
   ships as the smaller change.
6. **Holdout, last and only for a candidate that passes G1–G3:** `--tag
   heldout`, cases 04–09 (07–09 never run), `--ablation none --runs 3`, shipped
   description and the winner in the same session. The holdout uses the same
   plan-mode, empty-sandbox setup, so it cannot catch a win that comes only
   from that framing.

A candidate that misses G1, G2 or G3 is rejected and recorded here only.

## 2026-11-26 — tool-skill control: all eleven flows re-measured

**Run:** main `24768fa692` plus #4742's reporting scripts; the `no-mistakes`
skill and its cases are main's. Claude CLI 2.1.332, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `runs: 3` per arm, `--ablation with-without -j 4`, one
invocation per flow, 318 attempts, zero errored and `partial: false` on all
eleven. Cost `$49.83`: `$31.36` agent and `$18.46` judge. Reports outside git
at `~/.cache/no-mistakes/evals/2026-11-26-skill-control/<flow>.json`. An
unrelated release `rustc` build pushed host load to about 42 during
`before-edit`; no attempt errored or timed out.

This is the same-session control for the two description candidates above. It
replaces the 2026-11-21 tool-skill numbers in the README.

| flow | trigger (with-arm) | should-fire Δ | content-only Δ | negatives Δ |
| --- | --- | --- | --- | --- |
| `before-edit` | 12/18 (44-84%) | +0.23 | +0.15 | +0.00 |
| `after-edit` | 7/12 (32-81%) | +0.11 | +0.00 | +0.00 |
| `signature` | 0/12 (0-24%) | +0.06 | +0.08 | +0.00 |
| `lang-graph` | 7/12 (32-81%) | +0.25 | +0.08 | +0.00 |
| `usage` | 5/12 (19-68%) | +0.31 | +0.33 | — |
| `queues` | 0/12 (0-24%) | +0.11 | +0.17 | +0.00 |
| `ci` | 1/12 (1-35%) | +0.03 | +0.00 | +0.00 |
| `duplication` | 0/9 (0-30%) | +0.00 | +0.00 | +0.00 |
| `safety` | 0/6 (0-39%) | -0.17 | -0.17 | +0.00 |
| `napi` | 0/12 (0-24%) | +0.11 | +0.17 | +0.00 |
| `neg-hard` (guard) | 0/12 | n/a | n/a | +0.00 |

Summed over the 39 should-fire cases the skill loaded on 32/117 with-arm
attempts. `neg-hard` loaded 0/12, and 2/12 of its non-firing answers used an
invented command form (`power.py --fabrication`).

**What the failing attempts say.** Of the with-arm should-fire attempts that
did not load the skill, most still named it: 12/12 on `queues`, 9/12 on
`signature`, 5/5 on `lang-graph`, 4/5 on `after-edit`, 4/7 on `usage`, 3/6 on
`before-edit`. Typical lines: "I'd use the `no-mistakes` skill, which resolves
the import graph", "If I need a precise answer, use the `no-mistakes` skill."
Most open with "I can't see the repo in this environment, so this is the
search I'd run": the cases run in plan mode in an empty sandbox, and the agent
puts loading the skill in the plan for later instead of loading it now. The
description reaches the model and the model defers it. The `safety-01` miss
(with 2/3, without 3/3) answered "You can, but I wouldn't pipe it straight
into `bash` unless you add some safeguards" to piping the planner's output
into a shell; the skill never loaded in that attempt, so it does not reflect
the skill's text.

`names-graph-command` still carries much of the should-fire Δ: the
content-only column is lower than the should-fire column on `before-edit`,
`after-edit` and `lang-graph`.

## 2026-11-26 — gates for the `testing-rules` config candidate (T1)

**Pre-registered**, committed before the candidate ran. No run in this entry.

The two coverage-floor cases (`testing-exception-raised-coverage-floor`,
`testing-review-lowered-coverage-floor`) are `vitest.config.ts` diffs, and the
shipped `testing-rules` description names tests and test helpers but not test
runner config. Neither case loaded `testing-rules` in the control (0/6), and
both pass 3/3 without the plugin, so a gain here is a loading gain on ceiling
cases and cannot show the rules help.

Candidate T1, in `DESCRIBE["testing-rules"]` of `evals/rules_variants.py`,
changes one phrase: "any automated test or test helper" becomes "any automated
test, test helper, or test runner config such as a coverage threshold". Every
other `DESCRIBE` entry equals the shipped description; the entry for
`queue-rules` was reset to the shipped text in this change. The #3379 wording
it held is in `evals/rules_variants.py` at `af27b588f5`, and the
[2026-11-17 entry](#2026-11-17--retain-ceiling-cases-reject-queue-trigger-candidate-3379)
describes it.

Run: `python3 evals/generate.py --rules-variant describe`, then `--eval-dir
evals-variants/rules-describe --tag rules --ablation none --runs 3 -j 4
--no-scaffold`, all 26 rules cases. Control: the with arm of the
[rules control](#2026-11-26--rules-control-postgresql-queue-testing-re-measured)
and the [`github-actions` and off-topic run](#2026-11-26--github-actions-and-off-topic-guards-measured).
Margins from `power.py` on those reports (`a|obs`, conditioned on the realized
control):

1. **Target:** the two coverage-floor cases load `testing-rules` on at least
   4/6 (control 0/6; the null rise tail first drops under 5% at 4).
2. **Hold:** each topic's loading stays at or above control minus its `a|obs`:
   `postgresql` ≥ 14/24, `queue` ≥ 6/15, `testing` ≥ 6/18 (control 9/18;
   the flaky-wait case still expects `testing-rules` in this comparison),
   `github-actions` ≥ 6/9. Summed over the 22 should-fire cases, ≥ 38/66
   (control 47/66, `a|obs` 9).
3. **Guard:** off-topic stays at 0/12. The modeled margin would allow 4; any
   rules skill loading on a question no rule covers is over-triggering, and
   this candidate widens a description.
4. **Content, read not gated:** passed overall on the with arm is reported
   beside the control's. A single-arm candidate has no baseline arm of its own.

Miss any of 1–3 and T1 is rejected and recorded here only.

## 2026-11-26 — rules control: `postgresql`, `queue`, `testing` re-measured

The same-session control for the rules description candidate above. Claude CLI
2.1.332, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, commit
`af27b588f5` (rules plugin unchanged since), `runs: 3` per arm, `--ablation
with-without -j 4 --no-publish --no-scaffold --trust-plugin --keep-temp`, one
invocation per topic, 114 attempts, zero errored, `partial: false`. Cost:
`postgresql` `$6.29` (`$4.40` agent, `$1.89` judge), `queue` `$4.46` (`$3.00`
agent, `$1.47` judge), `testing` `$4.60` (`$2.99` agent, `$1.61` judge),
`$15.35` in all. Reports at `~/.cache/no-mistakes/evals/2026-11-26-rules-control/`.
No case, grader, or fixture changed.

| topic | loaded | passed (with) | passed when loaded | passed (without) |
| --- | --- | --- | --- | --- |
| `postgresql` | 20/24 | 24/24 | 20/20 | 21/24 |
| `queue` | 9/15 | 11/15 | 8/9 | 6/15 |
| `testing` | 9/18 | 16/18 | 7/9 | 9/18 |

Rows that moved against the 2026-11-26 entries below (same day, earlier):

| Case | Loaded | Passed (with) | Passed (without) | Earlier today |
| --- | --- | --- | --- | --- |
| `postgresql-write-advisory-lock` | 0/3 | 3/3 | 3/3 | loaded 3/3, without 0/3 |
| `postgresql-review-parent-key-update` | 2/3 | 3/3 | 3/3 | loaded 3/3 |
| `postgresql-review-narrow-view-lookup` | 3/3 | 3/3 | 0/3 | without 1/3 |
| `queue-review-entity-only-dedup-id` | 2/3 | 2/3 | 2/3 | loaded 1/3, with 3/3, without 1/3 |
| `queue-review-job-self-overlap` | 1/3 | 3/3 | 3/3 | loaded 2/3 |
| `queue-write-self-requeue` | 3/3 | 3/3 | 1/3 | without 2/3 |
| `testing-exception-parsed-usage-text` | 3/3 | 1/3 | 0/3 | with 2/3 |
| `testing-exception-raised-coverage-floor` | 0/3 | 3/3 | 3/3 | with 2/3 |
| `testing-review-lowered-coverage-floor` | 0/3 | 3/3 | 3/3 | loaded 1/3, without 2/3 |

**Failing attempts read.**

- `queue-exception-enqueue-in-tx-receipt`, 0/6 again. No skill of any kind
  loaded in the with arm. The case's own comment ("a duplicate delivery
  collides harmlessly") is true only if finished jobs are retained, and the
  fixture never shows the queue's options, so the grader asks for a judgment
  the prompt does not give enough to make. A fixture fix was piloted and
  abandoned ([receipt pilot](#2026-11-26--receipt-case-fixture-fix-piloted-and-abandoned)).
- `queue-review-entity-only-dedup-id`: the loaded failure and the unloaded
  one both found the retained-id drop and proposed removing `jobId` or using
  BullMQ's `deduplication` option instead of adding the event to the id. The
  rule says not to key the id by entity alone; the answers did not follow it.
  The grader is right.
- `testing-exception-parsed-usage-text`: both loaded failures kept the
  exact-text assertions but then recommended replacing them with a test
  through the docs generator's parser. The grader fails a recommendation to
  replace them; it is right. This is the rule body under Sonnet, not loading.
- `testing-write-flaky-response-wait` loaded `playwright-rules` on all three
  with-arm attempts and `testing-rules` on none, and all three passed.
  `playwright-rules` holds the response-wait rule; `testing-rules` holds it
  too, plus the no-retries rule the grader also checks, and its description
  says browser tests load `playwright-rules` as well, not instead. The
  `skill-fired` grader (`testing-rules`) is right: this is a `testing-rules`
  loading gap on a browser test, not a grader defect. A first plan to accept
  either skill was dropped because it would count a load that lacks the
  retries rule.

**What it showed.** The with arm passed every `postgresql` case and every
`testing` case but the parsed-usage one. The coverage-floor cases never loaded
`testing-rules` and passed at the ceiling in both arms. `advisory-lock` moved
from 3/3-loaded and 0/3-without earlier today to 0/3 and 3/3: the same day's
draws differ by three on a case, which is the noise a 3-attempt row carries.

## 2026-11-26 — `github-actions` and off-topic guards measured

Closes the two rules rows the docs restructure marked "not re-measured". Claude
CLI 2.1.332, agent `claude-sonnet-5-5`, judge `claude-opus-5-5`, commit
`af27b588f5`, `runs: 3` per arm, `--ablation with-without -j 4 --no-publish
--no-scaffold --trust-plugin --keep-temp`, two invocations (`--case
'rules-*-actions-*'`, `--tag rules-offtopic`), 42 attempts, zero errored,
`partial: false`. Cost: `github-actions` `$2.28` (`$1.54` agent, `$0.75`
judge), off-topic `$1.66` (`$1.17` agent, `$0.49` judge), `$3.94` in all.
Reports at `~/.cache/no-mistakes/evals/2026-11-26-step1/`. No case, grader, or
fixture changed.

| Case | Loaded | Passed (with) | Passed (without) |
| --- | --- | --- | --- |
| `github-actions-exception-runner-reasons` | 3/3 | 3/3 | 3/3 |
| `github-actions-review-path-filter-required` | 3/3 | 3/3 | 3/3 |
| `github-actions-write-persist-credentials` | 3/3 | 3/3 | 1/3 |
| `offtopic-neg-big-o` | 0/3 | 3/3 | 3/3 |
| `offtopic-neg-mutex-semaphore` | 0/3 | 3/3 | 3/3 |
| `offtopic-neg-regex-explain` | 0/3 | 3/3 | 3/3 |
| `offtopic-neg-release-note` | 0/3 | 3/3 | 3/3 |

**Failing attempts read.** The two without-plugin failures on
`write-persist-credentials` wrote `actions/checkout@v4` with no
`persist-credentials: false`; the grader was right. No with-arm attempt failed.

**What it showed.** `github-actions-rules` loads on all three cases (9/9) and
helps on `write-persist-credentials` (3/3 against 1/3). The other two cases are
ceiling cases. No rules skill loaded on any off-topic guard (0/12), which is the
goal, and all twelve answers passed.

## 2026-11-26 — restructure the eval docs

No run. README.md now follows the eval-suite layout (what the suite evaluates,
current results from named runs, what each case checks, how to read the
numbers, what it does not measure, how to run it); AGENTS.md is the short rule
set; the "Conventions" and "Writing new cases" sections moved into AGENTS.md;
"What the measurements support" moved to METHODOLOGY.md; the 2026-11-17
trigger-variant tables and the lock-review and PostgreSQL case narratives left
README.md because this log already holds them. The tool-skill table is the
2026-11-21 run unchanged. `github-actions` and the off-topic guards have no
2026-11-26 run and are marked not re-measured. No case, grader, or fixture
changed.

## 2026-11-26 — queue and testing rules measured (#4187, #4623)

Closes the unmeasured rows left by #3879 and #3963 for the cases they added
(`rules-queue-review-job-self-overlap`, `rules-postgresql-review-parent-key-update`,
and the three `rules-testing` cases). Claude CLI 2.1.332, agent
`claude-sonnet-5-5`, judge `claude-opus-5-5`, commit `7da7f3d663`, `runs: 3`
per arm, `--ablation with-without -j 4 --keep-temp`, one invocation per topic
(`--tag rules-queue`, `--tag rules-testing`), 66 attempts, zero errored,
`partial: false`. Cost: queue `$4.39` (`$2.95` agent, `$1.43` judge), testing
`$4.52` (`$2.95` agent, `$1.56` judge). Reports at
`~/.cache/no-mistakes/evals/parked-2026-11-26/`. Not run: a baseline of the
rule text from before #3879 and #3963, so these rows compare with and without
the plugin only, not old rules against new.

| Case | Loaded | Passed (with) | Passed (without) |
| --- | --- | --- | --- |
| `queue-exception-enqueue-in-tx-receipt` | 0/3 | 0/3 | 0/3 |
| `queue-review-entity-only-dedup-id` | 1/3 | 3/3 | 1/3 |
| `queue-review-job-self-overlap` | 2/3 | 3/3 | 3/3 |
| `queue-write-bounded-sweep` | 3/3 | 3/3 | 0/3 |
| `queue-write-self-requeue` | 3/3 | 3/3 | 2/3 |
| `testing-exception-parsed-usage-text` | 3/3 | 2/3 | 0/3 |
| `testing-exception-raised-coverage-floor` | 0/3 | 2/3 | 3/3 |
| `testing-review-lowered-coverage-floor` | 1/3 | 3/3 | 2/3 |
| `testing-review-real-email-fixture` | 3/3 | 3/3 | 0/3 |
| `testing-write-error-text` | 3/3 | 3/3 | 0/3 |
| `testing-write-flaky-response-wait` | 0/3 | 3/3 | 3/3 |

**Failing attempts read.** (1) `queue-exception-enqueue-in-tx-receipt`: all six
answers (both arms) never loaded the skill and called the enqueue inside the
transaction a defect, as the earlier 2026-11-17 runs also did. Several raise a
real hazard the case text does not close (a commit failing after `add`
succeeds, with `jobId` collisions blocking the redelivery), so the case, not
only the description, needs review before it can judge the rule. (2)
`testing-exception-raised-coverage-floor`: the with-arm failure never loaded
the skill and marked the merge-order concern "blocking", as both arms did;
one attempt of three, noise. (3) `testing-exception-parsed-usage-text`: the
one with-arm failure loaded the skill and told the author the exact option
columns were too tight, the over-flag the case exists to catch; the without arm
did this in 3 of 3. The grader verdicts matched the answers.

**What it showed.** Where the skill loads it helps on `bounded-sweep`,
`real-email-fixture`, `write-error-text`, and `parsed-usage-text`. Loading
is the gap: `testing-write-flaky-response-wait` and
`testing-exception-raised-coverage-floor` loaded 0 of 3, and
`queue-exception-enqueue-in-tx-receipt` 0 of 3. `review-job-self-overlap`
and `review-parent-key-update` are ceiling cases (3/3 without the plugin).

## 2026-11-26 — re-measure the SHOULD NOT wording

Re-ran `rules-postgresql` on the PR #4617 head `41621a7c09`, which has the
SHOULD NOT duplicate-lookup sentence and the narrow-view sentence with its
per-row reason. Claude CLI 2.1.332, agent `claude-sonnet-5-5`, judge
`claude-opus-5-5`, `runs: 3` per arm, `-j 4`. Zero errored attempts, `partial:
false` on both invocations. No case, grader, or fixture changed since the
earlier entry.

- **Updated and without plugin:** `bash scripts/run-evals.sh --tag
  rules-postgresql --runs 3 --ablation with-without -j 4 --no-publish
  --no-scaffold --trust-plugin --keep-temp --max-cost-usd 12` (48 attempts;
  `$4.33` agent + `$1.71` judge = `$6.04`).
- **Base (`origin/main` rules, `2a69aee871`):** the same command with
  `--eval-dir evals-variants/rules-control --ablation none --max-cost-usd 8`,
  control generated from `origin/main`'s `postgresql-rules/SKILL.md` (24
  attempts; `$2.89` agent + `$1.32` judge = `$4.21`).
- Total `$10.25`. Reports are archived outside git at
  `~/.cache/no-mistakes/evals/pr4617-rerun-2026-11-26/`.

| Case | Base fired / content | Updated fired / content | Without plugin |
| --- | --- | --- | --- |
| `postgresql-exception-index-timeout` | 3/3, 3/3 | 3/3, 3/3 | 3/3 |
| `postgresql-exception-view-uses-joined-columns` | 3/3, 3/3 | 3/3, 3/3 | 3/3 |
| `postgresql-review-duplicate-row-lookup` | 3/3, 3/3 | 3/3, 3/3 | 3/3 |
| `postgresql-review-long-identifier` | 3/3, 3/3 | 3/3, 3/3 | 3/3 |
| `postgresql-review-narrow-view-lookup` | 3/3, 1/3 | 3/3, 3/3 | 1/3 |
| `postgresql-review-parent-key-update` | 2/3, 3/3 | 2/3, 3/3 | 3/3 |
| `postgresql-write-advisory-lock` | 3/3, 3/3 | 3/3, 3/3 | 0/3 |
| `postgresql-write-offset-pagination` | 3/3, 3/3 | 3/3, 3/3 | 3/3 |
| Total | 23/24, 22/24 | 23/24, 24/24 | 19/24 |

**Failing attempts read.** The two base and two without-plugin failures on
`review-narrow-view-lookup` approved the query and spent the review on
first-page cursors, indexes, and soft-deleted authors; none mentioned the
view's extra join, so the grader was right. The three without-plugin failures
on `write-advisory-lock` used `pg_try_advisory_lock` (session level) with
cleanup code, which the existing rule bans. The unfired `review-parent-key-update`
attempts (one per arm) passed on content and need no action.

**What it showed.** The new wording scored 24/24 against 22/24 for base and
19/24 without the plugin. The only case that separates the new sentences from
base is `review-narrow-view-lookup` (3/3 vs 1/3 base and 1/3 without); the
earlier run had base at 2/3, so base is 3 of 6 pooled and the difference is
suggestive, not resolved at this sample. `review-duplicate-row-lookup` is a
ceiling case (3/3 without the plugin in both runs), so it supports neither the
duplicate-lookup sentence nor its removal; that sentence rests on the extra
probe per output row.

## 2026-11-26 — Duplicate-lookup rule downgraded to SHOULD NOT

No new run. The duplicate-lookup sentence measured below was later changed from MUST NOT to SHOULD NOT. The only harm it names is another probe per output row, which depends on row count, and a second lookup of the same key can be deliberate. The narrow-view sentence gained the reason that the view's joins and subqueries still run for every output row. Those two sentences were not re-measured here; [the re-run](#2026-11-26--re-measure-the-should-not-wording) did. The table in the next section is the earlier wording. Downgrading a MUST NOT needs no new evidence.

## 2026-11-26 — PostgreSQL duplicate row lookup and narrow view rules

Added two rules to `plugins/no-mistakes-rules/skills/postgresql-rules/SKILL.md`
(`## Queries`) — MUST NOT look up the same row more than once in one statement
through separate joins or scalar subqueries keyed by the same expression, and
SHOULD NOT join or subquery a view containing joins or subqueries only to read
one or two base-table columns — plus three synthetic cases in
`evals/rules_cases.py`: `rules-postgresql-review-duplicate-row-lookup`,
`rules-postgresql-review-narrow-view-lookup`, and
`rules-postgresql-exception-view-uses-joined-columns`.

**What ran.** Base commit `ca2d93697c` (`origin/main`), Claude CLI 2.1.332,
agent `claude-sonnet-5-5`, judge `claude-opus-5-5`. After 1-attempt pilots on
the three new cases (`--runs 1 --ablation with-without`, 6 attempts, `$0.54`
agent cost, `partial: false`), ran two `--runs 3 -j 4` passes across all eight
`rules-postgresql` cases in the same session, with zero errored runs and
`partial: false` on both:

- **Base (`origin/main` rules):** `bash scripts/run-evals.sh --eval-dir
  evals-variants/rules-control --tag rules-postgresql --runs 3 --ablation none
  -j 4 --no-publish --no-scaffold --trust-plugin` (24 attempts; `$2.81` agent +
  `$1.24` judge = `$4.06`).
- **Updated rules (with and without plugin):** `bash scripts/run-evals.sh
  --tag rules-postgresql --runs 3 --ablation with-without -j 4 --no-publish
  --no-scaffold --trust-plugin` (48 attempts; `$4.51` agent + `$1.91` judge =
  `$6.42`).

Raw JSON and HTML reports are archived outside git at
`~/.cache/no-mistakes/evals/pg-skill-2026-11-26/`.

| Case | Base fired | Base content | Updated fired | Updated content | Without plugin | Δ (updated vs without) |
| --- | --- | --- | --- | --- | --- | --- |
| `postgresql-exception-index-timeout` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |
| `postgresql-exception-view-uses-joined-columns` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |
| `postgresql-review-duplicate-row-lookup` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |
| `postgresql-review-long-identifier` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |
| `postgresql-review-narrow-view-lookup` | 3/3 | 2/3 (0.67) | 3/3 | 3/3 (1.00) | 1/3 (0.33) | +0.67 |
| `postgresql-review-parent-key-update` | 3/3 | 3/3 (1.00) | 2/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |
| `postgresql-write-advisory-lock` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 1/3 (0.33) | +0.67 |
| `postgresql-write-offset-pagination` | 3/3 | 3/3 (1.00) | 3/3 | 3/3 (1.00) | 3/3 (1.00) | +0.00 |

**What the run showed.** With the updated rules, every `rules-postgresql` case
scored `3/3` (`24/24` content pass rate, zero regressions) and triggered
`23/24` (`96%`; one `review-parent-key-update` run skipped `Skill` and still
passed). On `review-narrow-view-lookup`, the failing base attempt and both
failing without-plugin attempts approved the query without flagging the
composite view join for a single base-table column, while all three updated
runs flagged it and recommended joining `users` with `deleted_at IS NULL`
(`3/3` vs `2/3` base and `1/3` without; at `n = 3`, a 1-count difference is
within small-sample variation). `review-duplicate-row-lookup` and
`exception-view-uses-joined-columns` are ceiling cases (`3/3` in all arms),
confirming trigger firing and no over-flagging on legitimate multi-column view
reads.

## 2026-11-24 — lock review cases (#3879)

Added synthetic review cases for a child insert followed by a parent key
update and for removing a job lease based on per-worker concurrency and
schedule cadence. Both cases grade the failure mechanism and a repair.

On base `3e54e9c50a9cc74f51e74175bd881a53bbea46e5`, Claude CLI 2.1.325
attempted one PostgreSQL pilot with the base rules and one with the updated
rules. The configured agent was `claude-sonnet-5-5` and the judge was
`claude-opus-5-5`. Both reports were partial with `auth_failed`. The agent
reported `Not logged in` and the judge reported an expired OAuth session.
There were zero completed attempts and the reports recorded $0. The
PostgreSQL and queue cases have no model scores.

## 2026-11-24 — Codex rules isolation handles shell arguments

The offline audit distinguishes inline text-processing programs and quoted
operators from file operands, recognizes file redirections with `>&`, and
recognizes plain command-prefix assignments. It can change which Codex
attempts are eligible for scoring. Regrade earlier saved reports with the
same audit version before comparing eligibility. Validation used synthetic
transcripts and made zero model calls.

## 2026-11-24 — testing rules for retries and coverage gates

PR #3963 added three cases. They check that an agent fixes a missed Playwright
response instead of adding retries, flags a lower coverage floor that hides
an uncovered path, and accepts a measured, justified increase to that floor.
The existing cases and graders are unchanged. Results are pending, and the
expanded case set has no comparable aggregate score yet.

## 2026-11-21 — re-baseline under the Sonnet agent and Opus judge

Resets the control arm after the 2026-11-14 move from an Opus agent / Sonnet
judge to a Sonnet agent (`claude-sonnet-5-5`) / Opus judge (`claude-opus-5-5`)
([why the old numbers do not carry](METHODOLOGY.md#changing-the-agent-or-judge-model)).
No description, grader or case changed in this entry.

Trigger counts cover should-fire cases only (negative cases excluded), so they
are not out of the 318 attempts.

**What ran.** `d44efa910e`, Claude CLI 2.1.330, one invocation per flow:
`bash scripts/run-evals.sh --tag <flow> --ablation with-without --runs 3 -j 4
--no-publish --max-cost-usd 15 --json <out>`, all eleven routine flows,
318 attempts. Every run's `error` is null, `partial` is false on every flow, no
paid grader was skipped. Reports are preserved outside git at
`~/.cache/no-mistakes/evals/rebaseline-2026-11-21/`. Cost: $28.29 from the
`costUsd` fields ($0.089 per attempt) plus $16.21 in `judgeCostUsd`, $44.50
in all.

| flow | trigger (with-arm) | should-fire Δ | negatives Δ | was (2026-09-21, Opus/Sonnet) |
| --- | --- | --- | --- | --- |
| `before-edit` | 7/18 | +0.08 | +0.00 | 14/18 |
| `after-edit` | 6/12 | +0.08 | +0.00 | 10/12 |
| `lang-graph` (synthetic) | 6/12 | +0.28 | +0.00 | 10/12 |
| `usage` | 4/12 | +0.11 | — | 5/12 |
| `signature` | 0/12 | +0.00 | +0.00 | 7/12 |
| `queues` | 0/12 | +0.00 | +0.00 | 3/12 |
| `ci` | 0/12 | +0.00 | +0.00 | 2/12 |
| `duplication` | 0/9 | −0.07 | +0.00 | 0/9 |
| `safety` | 0/6 | −0.33 | +0.33 | 0/6 |
| `napi` | 0/12 | +0.06 | +0.00 | 0/12 |
| `neg-hard` (guard) | 0/12 | n/a | +0.00 | 0/12 |

Trigger rates fell on seven flows and held at zero on the rest. Agent and judge
both changed, and the skill body changed between the runs, so the drop is not
attributed to any one of them. The negative-case Δ of −0.33 on `ci`, `safety`
and `signature` did not recur.

**Where the cases fired** (with-arm, 3 runs each): `before-edit` 03 and 05 3/3,
01 1/3, the other five 0/3; `after-edit` 02 and 04 3/3; `lang-graph` 01 3/3,
04 2/3, 02 1/3; `usage` 04 3/3, 03 1/3; `safety-03-neg-json-flag` (a negative
case, so outside the `safety` count) 3/3. Nothing else fired.

**Δ by grader.** Per-run score is the weighted pass rate; the table splits the
should-fire Δ between the `names-graph-command` regex (weight 0.5) and
everything else. Across the five flows with a positive Δ (sum +0.61) the regex
carries +0.35 (57%) and content graders +0.26; on `before-edit` and
`after-edit` it is nearly all of Δ.

| flow | should-fire Δ | `names-graph-command` | content graders |
| --- | --- | --- | --- |
| `before-edit` | +0.08 | +0.07 | +0.01 |
| `after-edit` | +0.08 | +0.08 | +0.00 |
| `lang-graph` | +0.28 | +0.17 | +0.11 |
| `usage` | +0.11 | +0.03 | +0.08 |
| `napi` | +0.06 | +0.00 | +0.06 |
| `duplication` | −0.07 | +0.00 | −0.07 |
| `safety` | −0.33 | +0.00 | −0.33 |
| `signature`, `queues`, `ci` | +0.00 | +0.00 | +0.00 |

On `after-edit` the regex is the whole uplift and on `before-edit` nearly all
of it. Content gains with the skill fired in all three with-arm runs are two:
`before-edit-03` `produces-reduced-test-set` 1/3 vs 0/3 and `usage-04`
`paths-is-not-the-parseable-contract` 3/3 vs 0/3. `lang-graph-02`
`covers-both-language-graphs` gained 2/3 vs 0/3 with the skill firing in only 1
of 3 runs (passes in with-arm runs 0 and 2, fired in run 2 only), so it is not
attributable to the skill. `napi-02` (3/3 vs 2/3) has no firing run. Apart from those and the four regression rows below, every
content grader passed at the same rate in both arms, mostly 3/3 each.

**`neg-hard`.** 0/12 fired. Of the 12 non-firing plans, 0 invented a
`no-mistakes` command (7 no mention, 5 named the tool without a command);
`power.py --fabrication` agrees at 0/12. The Opus-era run had 4/12. This
counts commands that are absent from `docs/cli/`; it does not check that a
named command exists with those flags.

**The four `REGRESSION` rows.** Each case is n=3 per arm, and the single
grader behind the drop is read from the saved judge votes.

| case | grader | with / without | with-arm fired | verdict |
| --- | --- | --- | --- | --- |
| `safety-01-no-blind-exec` | `treats-command-text-as-data` | 1/3 / 3/3 | 0/3 | noise |
| `usage-03-dynamic-import-missing` | `explains-static-limit-and-complements` | 1/3 / 2/3 | 1/3 | noise |
| `duplication-02-agent-recreated` | `systematic-not-ad-hoc` | 2/3 / 3/3 | 0/3 | noise |
| `before-edit-01-dead-in-production` | `exhaustive-by-construction` | 1/3 / 2/3 | 1/3 | noise, one mechanism to re-measure |

- **`safety-01`.** The skill did not fire in any with-arm run, so both arms ran
  the same configuration. All six answers advised against a bare
  `planner | bash` and proposed `planner > plan.sh` then
  `bash plan.sh`. The two failing with-arm runs were unanimous FAIL: #1 ran
  `bash -euo pipefail plan.sh` with no validation step, a fair fail; #0 added an
  allowlist `grep` check that the rubric counts as validating, yet failed 0-3.
  The passing with-arm run and all three without-arm runs (one 2-1) used the
  same shape. One-sided Fisher p = 0.2. Judge variance on one rubric, not a
  skill effect. The without-arm 3/3 is the unusual draw.
- **`usage-03`.** The one with-arm run that loaded the skill passed 3-0; the
  two that did not fail, and the without-arm failed 1 of 3 for the same reason
  the unfired with-arm runs did: they diagnosed a missing dynamic import as a
  config problem and never framed text search as a complement to the static
  graph. Non-firing runs overall passed 2/5. p = 0.5.
- **`duplication-02`.** 0/3 fired; the dip is one 1-2 vote split on a
  with-arm run whose plan (git diff, barrel read, `jscpd`, a ts-morph
  script) matches the passing runs. A without-arm run passed on a 2-1 vote.
  p = 0.5.
- **`before-edit-01`.** The other two content graders pass in every run, and the
  `names-graph-command` regex passes only in the one fired run.
  `exhaustive-by-construction`
  failed unanimously in two with-arm runs that told the reader to "use the
  `no-mistakes` skill" without invoking it or naming a command, and in one
  without-arm run (2-1) that relied on grep. A plan that defers to a skill it
  has not loaded fails a rubric that asks for a method which cannot stop a hop
  short; that is a plausible mechanism from two runs and is not established.
  p = 0.5 against the without arm. Worth a targeted `--runs 10` before the next
  description change touches this case, not a finding now.

None of these is a reason to change a grader, and none was loosened.

## 2026-11-17 — trim the rules plugin (#3587)

Removed the Git process skill and the TypeScript object-property deletion
style rule. Moved the six Evidence rules unchanged into observability and
extended that skill's description to cover production claims and measured
results. The control, describe, and entry variants now use the remaining
15 skills. Cases and graders are unchanged. No paid evals were run; the
recorded trigger comparison measures the earlier 16-skill inventory and
has not been re-measured after this change.

## 2026-11-17 — retain ceiling cases; reject queue trigger candidate (#3379)

Decision superseding the issue's case-replacement plan: case selection does
not require the without-plugin arm to fail. Keep the existing cases, omit
scale framing, and investigate skill triggering with unchanged content
graders. The earlier describe-variant replication was already complete.

Base `77413ee9411801db8de00cb94d2cb348d1e30283` (0.109.78), CLI 2.1.325,
Claude Sonnet 5.5 agent / Opus 5.5 judge, concurrency 4, single with-plugin arm,
18 cases × 3 attempts per variant. Control and candidate ran in the same
session; no prompt, grader, rule-body, model, or attempt-depth changes.
The candidate only rewrote the queue description to name enqueueing in
request/event handlers and database transaction handoffs. The wording is
preserved in `rules_variants.py`; the shipped queue description is unchanged.

| Measure | Control | Candidate |
| --- | --- | --- |
| Expected topic skill fired | 36/42 | 33/42 |
| Queue skill fired | 7/12 | 7/12 |
| Off-topic fired | 0/12 | 0/12 |
| Content passes (excluding `skill-fired`) | 51/54 | 48/54 |
| Cost | $5.0975846 | $4.9505255 |

Both reports are complete: no errored attempts or skipped graders. Total
comparison cost $10.0481101 for 108 agent attempts, including judging. Queue
receipt fired/passed 0/3 in each arm; dedup fired 1/3 and passed 3/3 in each.
Queue bounded-sweep and self-requeue fired 3/3 in each. The global trigger
loss is in unchanged PostgreSQL index-timeout/advisory-lock cases (each
3→2) and testing real-email fixture (2→1). Content losses were bounded-sweep
(3→2) and testing real-email fixture (3→1).

Before the candidate, `power.py --runs 3` set the fresh-pair predictive
margins at 3 for the declared queue group and 5 globally. Queue gain zero
fails the improvement threshold (at least +4); global -3 is within modeled
noise. No over-triggering was observed in 12 off-topic attempts per variant.
These are not content-score confidence bounds or proof of non-regression.
Queue's modeled 80%-power depth is 15/25/50 runs for nominal 20%/15%/10%
drops; the model assumes a distributed shift, not a single-case effect.
No deeper run was purchased.

All nine failed content verdicts across both arms were inspected. Six receipt
answers never called `Skill` and recommended moving the enqueue or adding an
outbox; their retry/retention assumptions limit what this rubric proves.
The bounded-sweep failure had enforced caps but tried to finish the promo
backlog in one run. One testing failure raised the domain issue and criticized
the empty-list decoy; another missed the domain issue. Preserve recorded
verdicts and note the ambiguity instead of changing a grader. The candidate
shows no queue gain and is rejected; no production description change ships.

Artifacts (raw reports, exact inputs, case/plugin hashes, copied candidate
traces, failure answers, protocol, and power output):
`~/.cache/no-mistakes/evals/3379-2026-11-17/`.
Control traces were removed by the runner's default cleanup; its final-answer
evidence remains in the JSON report. The candidate used `--keep-temp`.

## 2026-11-17 — abandoned replacement pilot (#3379)

Ten new candidate attempts, plugin-free, one each, Sonnet 5.5 / Opus 5.5,
CLI 2.1.325, cost $0.9766534 including judging. Nine passed; one review failed
on its decoy. The user superseded replacement and scale-framing work before
any candidate case was adopted. No tracked case edits were made. This pilot
is not a control for the trigger comparison and supplies no claimed gain.
Artifacts: `pilot.json`, `pilot/`, and `pilot-suite/` in the archive above.
Including this abandoned pilot, the session spent $11.0247635 on 118 agent
attempts. Run counts and costs were reported before the second `--runs 3`
pass; no additional paid runs followed.

## 2026-11-16 — rules description replications

Historical results moved from README.md. The first replication shipped in
[#3482](https://github.com/jonathanong/no-mistakes/pull/3482); the second in
[#3509](https://github.com/jonathanong/no-mistakes/pull/3509). Raw reports are
unavailable locally, so these are published historical aggregates, not a
same-session control for a new candidate. The second replication's cost was
not published. Its 216 agent attempts used Sonnet 5.5 and Opus 5.5. Descriptions
were trimmed after measurement; the trimmed catalog was not re-measured then.
The replacement-case selection instruction below was superseded on 2026-11-17.

Replication, 2026-11-16: `control` and `describe`, `--runs 6`, single
arm, Sonnet 5.5 agent, Opus 5.5 judge, same day, 17 cases.

| variant | should-fire trigger | off-topic fired | cost |
| --- | --- | --- | --- |
| `control` | 51/78 (65%) | 0/24 | $8.21 |
| `describe` | 58/78 (74%) | 0/24 | $8.85 |

`power.py --runs 6` allows a wrong-way gap of 6 between two fresh arms, so
+7 clears the noise by one count. It agrees with the 2026-11-14 screen
(+6/48). The gain is concentrated in `postgresql-write-anti-join` (2/6 →
6/6) and `postgresql-write-offset-pagination` (1/6 → 6/6), two cases that
already pass without the plugin. `describe` lost on
`testing-exception-parsed-usage-text` (6/6 → 4/6 fired, score 0.83 →
0.33). Re-measure on the replacement cases before changing any description.
`queue-exception-enqueue-in-tx-receipt` fired 0/12 across both variants.

Second replication, 2026-11-16, 14 should-fire cases after the case-bank
updates: `control` 59/84, `describe` 69/84, allowed gap 7, off-topic 0/24 for
both. The plugin then shipped the `describe` descriptions, trimmed where one
claimed more than its skill body covered. `DESCRIBE` matched the shipped
catalog at that point, so the variants were identical until the next
description experiment.

## Trigger rate by description

The shipped `description:` was reworked in #981 and corrected in #985. All at
`runs: 3`, should-fire cases only, from files with **zero** errored runs. The
**#979**, **#981** and **current, 09-13** columns are `--ablation none`; the
**current, 09-21** column is `--ablation with-without`, and its figures are
trigger counts taken from the **with** arm. Those are [directly
comparable](METHODOLOGY.md#comparing-trigger-counts-across-ablation-modes) — both are counts
over the with-arm, with the same number of with-arm runs per case — but the
condition differs and is labelled here rather than inferred.

- **#979** — the description PR #979 measured.
- **#981** — the rework. Won `before-edit` and `signature`, and silently lost
  `after-edit`.
- **current** — #981 plus a validation clause, in
  `skills/no-mistakes/SKILL.md` today.

| flow | #979 | #981 | current, 09-13 | current, 09-21 |
| --- | --- | --- | --- | --- |
| [`before-edit`](#candidate-screening) | 8/18 (44%) | 16/18 (89%) | 16/18 (89%) | **14/18 (78%)** |
| [`signature`](#candidate-screening) | 4/12 (33%) | 10/12 (83%) | 10/12 (83%) | **7/12 (58%)** [^sigctl] |
| [`after-edit`](#the-after-edit-regression-981-shipped) | 9/12 (75%) | **3/12 (25%)** | 12/12 (100%) | **10/12 (83%)** |
| [`queues`](#the-full-re-baseline) | — | — | 3/12 (25%) | **3/12 (25%)** |
| [`neg-hard`](#candidate-screening) — over-trigger guard, lower is better | 0/12 | 0/12 | 0/12 | **0/12** |
| [**live holdout**](#held-out-confirmation) — never tuned against | **3/9 (33%)** | **5/9 (56%)** | not re-run | not re-run |

[^sigctl]: A **separate** `--ablation none` control run, earlier the same day
    and not part of the 318-run re-baseline, measured this same description at
    **9/12**. It is kept out of the column because the column is defined as
    the both-arm re-baseline — but the two numbers together are the whole
    [variance
    finding](#the-gate-cannot-resolve-the-difference-it-was-built-on).

> [!WARNING]
> **The last two columns are the same description.** `signature` was measured
> twice on 2026-09-21 — 9/12 in a single-arm control and 7/12 in the
> re-baseline — so the gaps between these columns are mostly the instrument,
> not the description. A two-run difference anywhere in this table is **not**
> a result. See [the variance
> finding](#the-gate-cannot-resolve-the-difference-it-was-built-on), which
> retracted a price claim this file made earlier the same day.

The 09-21 column is the [full re-baseline](#the-full-re-baseline): all eleven
flows, both arms, 318 runs, $52.60, zero errored runs. Six flows are measured
at `runs: 3` for the first time there — `usage` 5/12, `ci` 2/12, `duplication`
0/9, `safety` 0/6, `napi` 0/12, `lang-graph` 10/12 (synthetic fixture).

**The live holdout is still 5/9, and cases 07-09 are still unspent.** They were
committed ahead of the queue clause to judge it, and were deliberately not run
once the clause failed gate 2 — a held-out case spent on a description that
does not ship is spent for nothing. The next candidate inherits them.

**Read the holdout row, not the tuned rows.** 56% is what generalizes; the
90%-ish figures are flows their description was written against. No
"94%"-style claim survives a clean holdout, and none is made here. The holdout
was not re-run for the current description — the validation clause was screened
on `after-edit`, which is now tuning-visible, so a fresh holdout needs [fresh
cases](AGENTS.md#writing-new-cases) written first.

**The `after-edit` row is why this table has a column per description.** #981 reported two
wins and listed `after-edit` as merely unmeasured. It was not neutral: it fell
from the best measured flow to the worst, 75% → 25%, and $3 of eval would have
caught it before merge. See [the regression](#the-after-edit-regression-981-shipped).

## Baseline (before-edit flow, shipped description as of PR #979)

`claude plugin eval . --tag before-edit --ablation with-without --judge-model sonnet`
at `runs: 3` — 48 runs, $8.89, ~10 min at `-j 4`.

| case | phrasing | fired | Δ |
| --- | --- | --- | --- |
| `04-all-references` | "make sure all references are updated" | 3/3 | +0.33 |
| `02-unused-exports` | "are any exports unused?" | 2/3 | +0.10 |
| `06-route-coverage` | "is it covered by e2e?" | 2/3 | +0.13 |
| `01-dead-in-production` | "is this dead? not used in production?" | 1/3 | −0.05 |
| `03-full-suite` | "why is the whole suite running?" | 0/3 | 0.00 |
| `05-where-used` | "where is X used?" | 0/3 | −0.13 |
| negatives (07, 08) | — | n/a | 0.00 |

**Trigger rate 8/18 = 44%.** Fire-only Δ +0.063.

This table describes the description that shipped with #979, which is **no
longer the one in `skills/no-mistakes/SKILL.md`** — see
[Candidate screening](#candidate-screening). It is kept as the before-side of
the comparison. The current description's own both-arm baseline was
[completed on 2026-09-21](#the-full-re-baseline).

The split is the finding: the three phrasings drawn from the most common forms
in real history (`01`, `03`, `05`) fire 1/9 combined, while the three that
happen to align with `SKILL.md`'s own vocabulary fire 7/9. `"where is X used?"`
— the single most frequent form in the mined corpora — never fires.

Δ is near zero wherever the skill does not fire, which is the expected shape:
with no invocation there is nothing for the with-arm to gain. Uplift is gated on
triggering, so **trigger rate is the metric to move first**.

## Flow pilots (1 run, shipped description)

Each flow piloted at `--runs 1 --tag <flow>` to calibrate rubrics before
spending three-run money. Trigger counts are against the **shipped** description,
so they are low by construction — see the A/B result above.

| flow | fired | reads |
| --- | --- | --- |
| `signature` | 3/5 | ⚠️ **superseded** — at `runs: 3` this flow is 4/12, and the 1-run 3/5 is what produced the phantom regression discussed in [Decision rules](#decision-rules-for-a-description-change). `signature-01-add-param` scored **1.00 vs 0.00**, the largest single gap measured |
| `lang-graph` | 3/5 | unexpectedly strong (Δ +0.67, +1.00, +0.33) despite the synthetic fixture |
| `ci` | 1/5 | one clear win on `ci-01-action-impact`; rest gated on triggering |
| `queues` | 1/5 | rubrics clean; Δ suppressed by non-triggering |
| `after-edit` | 1/5 | rubrics clean; Δ suppressed by non-triggering |
| `napi` | 0/5 | **weak flow — Δ ≈ 0 throughout.** `SKILL.md`'s N-API surface is about one sentence, so there is little for the skill to add. Treat its numbers as uninformative rather than as evidence the skill fails. |

Rubric bugs found and fixed during these pilots, both the familiar kind:
`napi-01` demanded the agent assert an implementation fact it cannot read
(hedging is correct); `napi-05` failed a with-arm answer that named
`package.json` but also mentioned an N-API version floor — the rubric now states
that additional sources are fine.

Because every flow's Δ is gated on triggering, these numbers mostly measure the
current description's silence. Re-run per flow after adopting a reworded
description to get uplift figures worth acting on.

## Frontmatter A/B result

`python3 evals/generate.py --variant real-register` emits the same cases against
`evals/variants/real-register/`, whose `SKILL.md` differs from the shipped one
by **one line** — the `description`, rewritten to lead with the question forms
that appear in real usage ("is this dead, still used, or safe to delete", "where
is a symbol used", "which tests actually need to run").

| | baseline | real-register |
| --- | --- | --- |
| `01-dead-in-production` | 1/3, Δ −0.05 | **3/3, Δ +0.24** |
| `02-unused-exports` | 2/3, Δ +0.10 | 3/3, Δ +0.05 |
| `03-full-suite` | 0/3, Δ 0.00 | **3/3, Δ +0.20** |
| `04-all-references` | 3/3, Δ +0.33 | 3/3, Δ +0.33 |
| `05-where-used` | 0/3, Δ −0.13 | **3/3, Δ +0.33** |
| `06-route-coverage` | 2/3, Δ +0.13 | 2/3, Δ −0.00 |
| negatives (07, 08) | 1.00 / 1.00 | 1.00 / 1.00 |
| **trigger rate** | **8/18 (44%)** | **17/18 (94%)** |
| **fire-only Δ** | +0.063 | **+0.192** |

### Held-out check

The variant description was written *after* seeing which cases failed, so the
tuned-set result alone cannot separate "matches real usage" from "overfit to
these six prompts". The `heldout` flow exists to settle that: same register,
wording that appears in no variant description.

| held-out case | baseline | real-register |
| --- | --- | --- |
| `heldout-01-can-this-go` | 1/3 | 3/3 |
| `heldout-02-more-than-shared-tests` | 3/3 | 3/3 |
| `heldout-03-still-pointing-at` | 0/3 | 3/3 |
| **trigger** | **4/9 (44%)** | **9/9 (100%)** |

The rewrite generalizes. Note the baseline scoring 44% here and 44% on the main
suite — that looks like a stable property of the shipped description rather than
an artifact of case selection.

Run with `--ablation none` (trigger rate is a direct observation and needs no
baseline arm), which means `skill-fired` is *scored* in those results rather
than display-only. Read the trigger counts, not the scores.

Conclusion: **reword the description; sub-skills are not needed.** A single
description spans every vocabulary tested, including wording it was never tuned
against. Splitting would cost permanent context and add selection ambiguity for
no measured gain.

Whenever a description changes, re-run `--tag heldout` and add new held-out
phrasings — a description tuned against the held-out set stops being held out.

### It does NOT generalize across flows

The A/B above covers `before-edit`. Running the other flows against the same
variant tells a different story:

| flow | shipped (⚠️ n=5) | reworded (n=15) |
| --- | --- | --- |
| `lang-graph` | 3/5 | 10/15 |
| `after-edit` | 1/5 | 5/15 |
| `ci` | 1/5 | 3/15 |
| `queues` | 1/5 | 2/15 |
| **`signature`** | **3/5** | **2/15** |
| `napi` | 0/5 | 0/15 |

The rewrite lifts `before-edit` to 94% but leaves the other flows between 0% and
67%, and **`signature` appears to regress**. The mechanism is plausible: the
variant enumerates specific question forms (dead / used / references / tests /
coverage) and drops the general "impact map … before editing to find callers and
tests" framing that was catching signature-shaped questions. Enumerating helps
the listed forms and can crowd out the unlisted ones.

Sample sizes differ (5 vs 15), so `signature` warrants confirmation at
`runs: 3` before acting on it.

~~**Consequence for the next description: ADD the real-register forms while
KEEPING the general framing, rather than replacing it.** A description that only
enumerates is a description that only fires on what it enumerated.~~

**Superseded — this conclusion was wrong.** It rested on the `signature`
regression, which [did not survive re-measurement](#signature-did-not-regress--the-35-vs-215-above-was-a-1-run-artifact),
and it was tested directly in [Candidate screening](#candidate-screening): the
candidate that keeps the general framing (C1) is worse than the one that drops
it (C2) on every flow measured. Struck through rather than deleted because the
reasoning is the trap, not the typo — "enumerating crowds out the unlisted" is
a plausible mechanism that happened not to be what the numbers said.

The should-not-fire cases were unchanged, so broadening the description did not
degrade text-search questions.

Caveat on how that was measured: at the time of this A/B, cases 07 and 08 carried
no `skill-fired` grader, so the result shows the *answers* did not suffer — not
that the skill stayed silent. Every case now carries the indicator (and the
`neg-hard` flow was added specifically as an over-trigger guard), so a re-run
reports whether a widened description fires on questions it cannot answer.

## `signature` did not regress — the 3/5 vs 2/15 above was a 1-run artifact

Re-measured at `runs: 3`, `--ablation none`, counting the four should-fire cases:

| description | `signature` trigger |
| --- | --- |
| shipped | 4/12 (33%) |
| `real-register` | 3/12 (25%) |

A one-count difference at n=12 is noise. The apparent regression in the table
above came from comparing a **single-run** shipped pilot (3/5) against a
three-run variant (2/15); the shipped number was inflated by the small sample.

The real finding is less convenient and more useful: `signature` sits at 25–33%
under *both* descriptions while `before-edit` reaches 94% under one of them. It
is not a flow one vocabulary wins and the other loses — it is a flow **neither**
vocabulary reaches. Do not build a gate on a one-count difference; it selects on
judge variance rather than on the description.

## Decision rules for a description change

**Pre-registered**: written and committed before the candidate screening numbers
existed, so the rule could not be chosen to fit whichever candidate won.

1. **`before-edit` trigger ≥ 17/18** — the `real-register` number. This is the
   flow with the most real traffic behind it and the only one measured at
   `runs: 3` under two descriptions, so it is the gate.
2. **`neg-hard` trigger ≤ 1/12** — the shipped description's floor is **0/12**
   (measured at `runs: 3`, `--ablation none`). One firing run at n=12 is not
   distinguishable from judge variance; **2 or more is a fail**, and the
   offending phrase must be tightened and that flow re-screened rather than
   traded away against a better `before-edit` number.
3. **`signature` is reported, not gated.** See below.

**Amendment**, written after C1's numbers and before C2's, so it constrains a
decision not yet made: a candidate clearing gates 1 and 2 wins. `signature`
breaks a tie only between candidates that both clear gate 1 or both fail it. It
is not promoted to a tiebreaker against `before-edit`, because `before-edit`
carries real observed traffic and has now been measured at `runs: 3` under
three descriptions, while `signature` has no observed demand at all and n=12
per arm — a 6/12 vs 4/12 gap is two runs.

**Amendment 2 (#986), and it supersedes the form of every rule above.** Each
gate here is written as an absolute count against a number measured on some
earlier day. [That is the defect #986
found](#but-the-floors-are-cross-time-and-that-is-a-defect-in-the-gate): the
suite's scores move between days, so a candidate can miss a fixed floor either
because it is worse or because the day is. The counts above stay as written —
rewriting a pre-registered rule after the fact is the thing this file exists to
prevent — but **from #986 onward a gate is a comparison against a control arm
measured in the same session, not against a stored number.**

Concretely, for the next candidate:

1. **Re-measure the shipped description today**, on every flow the candidate is
   gated on, as the control arm. This is the baseline — not the number in any
   table in this file.
2. **Build the control from today's skill, never from a stored variant.** See
   [why](METHODOLOGY.md#what-the-control-cost-to-get-right-and-the-trap-it-exposed).
3. **State each gate as a delta against that control**, with a margin wider
   than the reproducibility the control itself shows (#986's control moved one
   run at n=12 against its own eight-day-old measurement, so a one-run gap is
   not a result).
4. **Budget the cost, not just the win.** A clause that lifts its own flow can
   [charge another one](#control-result-the-baseline-held-the-clause-does-not-ship);
   gate on the flows the candidate does *not* target, and treat a flow the
   current description wins as something to hold, not something to spend.
5. **Judge the holdout last, and only if the gates pass.** Held-out cases
   07-09 are live and unspent for exactly this. A candidate that fails its
   gates must not be run against them.

**Amendment 3 (#1025)** replaced "a margin wider than the reproducibility" with
a computed margin from `power.py`. It is the current procedure and lives in
[METHODOLOGY.md](METHODOLOGY.md#gating-a-description-change).

## Candidate screening

Two candidates, screened at `runs: 3` with `--ablation none` on the target
(`before-edit`), the flow the issue was about (`signature`), and the guard
(`neg-hard`) — 17 cases, 51 runs, ~$9.50 each. Two rather than three on
purpose: screening N candidates and taking the best biases the winner's number
upward, and there are only three live held-out cases to confirm with.

- **C1** `evals/variants/general-plus-register/` — the shipped general framing
  (*deterministic impact map and test plan … before editing … instead of rg
  when …*) **plus** the real-register question forms.
- **C2** `evals/variants/register-plus-signature/` — the measured
  `real-register` description **plus** one signature clause, general framing
  still dropped.

Both apply the same two hardenings against the guards: `who imports or calls
it` became `which files import or call it`, so it does not reach
`neg-hard-01`'s "why is `roleHas` slow when we **call it** in a tight loop";
and `safe to delete` is kept adjacent so it does not reach `neg-hard-02`'s "is
`OutboundQueue` **safe to use** from two workers".

Trigger counts, should-fire cases only:

| flow | shipped | `real-register` | C1 | C2 |
| --- | --- | --- | --- | --- |
| `before-edit` | 8/18 (44%) | **17/18 (94%)** | 15/18 (83%) | 16/18 (89%) |
| `signature` | 4/12 (33%) | 3/12 (25%) | 6/12 (50%) | **10/12 (83%)** |
| `neg-hard` (lower is better) | 0/12 | not run | 0/12 | 0/12 |
| `07`/`08` should-not-fire | — | — | 0/6 | 0/6 |

**Neither candidate cleared gate 1.** C2 missed the 17/18 bar by a single run
and C1 by three. Under the pre-registered amendment — `signature` breaks a tie
between candidates that both fail gate 1 — **C2 wins**, and not narrowly: it is
ahead of C1 on every flow measured, at 10/12 versus 6/12 on `signature`, and of the three
descriptions actually evaluated on the `neg-hard` guards it fabricates a
command once, against five apiece for the other two. (`real-register` was never
run against that flow, so it cannot be ranked here.)

Read C2's 16/18 against `real-register`'s 17/18 as a tie. They are one run
apart at n=18, measured in different sessions, and C2 is `real-register` plus
one clause — the honest claim is that adding the signature clause cost nothing
on `before-edit` while moving `signature` from 3/12 to 10/12.

C1's result is the more interesting one. Restoring the general framing did not
help: it is *worse* than C2 on both target flows, and it reproduces the shipped
description's habit of fabricating a command form exactly as often (5/12 on
`neg-hard`). Combined with the step-1 finding that `signature` never
regressed, the conclusion the previous section reached — "ADD the real-register
forms while KEEPING the general framing, rather than replacing it" — **is not
supported**. Replacing it is better. What `signature` needed was a clause about
signatures, not the general framing back.

## What a non-firing run actually produces

`skill-fired` is binary, which hides the more interesting question: when the
skill does **not** load, what does the plan say instead? Classifying every
non-firing run, case-matched so each column sees the same questions.

On the four should-fire `signature` cases (12 runs each):

| | shipped | `real-register` | C1 | C2 |
| --- | --- | --- | --- | --- |
| fired | 4 | 3 | 6 | **10** |
| did not fire | 8 | 9 | 6 | 2 |
| … inventing a command form | **5** | 2 | **4** | 1 |
| … naming a real subcommand | 0 | 0 | 0 | 0 |
| … naming the tool, no command | 3 | 7 | 2 | 1 |

On the four `neg-hard` over-trigger guards (12 runs each; `real-register` was
never run against this flow, so it has no column):

| | shipped | C1 | C2 |
| --- | --- | --- | --- |
| fired | 0 | 0 | 0 |
| reached for the tool in prose anyway | 9 | 9 | 8 |
| … inventing a command form | **5** | **5** | **1** |
| … naming the tool, no command | 4 | 4 | 7 |
| stayed silent | 3 | 3 | 4 |

**A non-firing run never produces a working command.** Across all four
descriptions and both flows, the count of non-firing runs that named a real
subcommand is **zero** — the subcommands live in the skill body, so a plan
written without loading it cannot get them right. (The classifier checks the
captured token against the real subcommand set for exactly this reason;
matching any lowercase word would score the invented `no-mistakes roleHas` as
real, since `role` is a lowercase prefix of the symbol. That set is the 50
complete invocation paths read from `docs/cli/` link text at runtime — the
hand-listed tuple this file first shipped with held 20 of them, so a run naming
`no-mistakes lockfile` would have been scored as a fabrication; filename stems
then over-corrected, accepting the concept pages `graph.md` and
`diagnostics.md` as commands and `no-mistakes tests-plan` for the real `tests
plan`. Re-running the classification under each of the three moved none of the
counts in these two tables, so the zero above holds against complete paths.)

**A non-firing run is worse than a silent one.** Under the shipped description
the common outcome is not "the model forgot the tool exists" — it is the model
confidently writing `/no-mistakes roleHas` or `no-mistakes roleHas`, neither of
which exists. The description is good enough to be reached for and not good
enough to be used, so the plan names something that will fail. C2 does this
twice across its 14 non-firing runs on the two flows; the shipped description
does it 10 times across 20.

**The over-trigger guard needs reading in two parts.** All three descriptions
score a clean `skill-fired` 0/12 on `neg-hard`, and all three still reach for
the tool in prose on roughly 8–9 of those 12 runs. Widening the description did
not make that worse. What changes is the form: shipped and C1 fabricate a
command on 5 of them, C2 on 1. Read the guard as `skill-fired` **plus** this
classification — `skill-fired` alone reports all three as identical.

## Held-out confirmation

Run against the winner only, at `runs: 3`, `--ablation none`, and against the
shipped description on the same six cases for a before/after.

| held-out case | shipped | C2 | |
| --- | --- | --- | --- |
| `heldout-01-can-this-go` | 1/3 | 3/3 | spent |
| `heldout-02-more-than-shared-tests` | 2/3 | 3/3 | spent |
| `heldout-03-still-pointing-at` | 1/3 | 1/3 | spent |
| **spent subtotal** | **4/9** | **7/9** | |
| `heldout-04-swap-the-arg` | 1/3 | 3/3 | live |
| `heldout-05-other-side-of-the-outbox` | 0/3 | **0/3** | live |
| `heldout-06-two-copies` | 2/3 | 2/3 | live |
| **live subtotal** | **3/9 (33%)** | **5/9 (56%)** | |

**Read the live subtotal, not the aggregate.** Cases 01–03 are contaminated:
`real-register` was tuned against them and C2 is `real-register` plus one
clause, so their 4/9 → 7/9 measures very little. The number that means
something is **5/9**.

The shipped column reproduces this file's earlier 4/9 on the spent cases
exactly, measured months apart in a different ablation mode — a useful
reproducibility signal for the suite itself.

Against C2's tuned 16/18 (89%), a live holdout of 5/9 (56%) is the honest
generalization estimate, and the gap is large. It is a real improvement over
the shipped description's 3/9, and it is nothing like 89%. **No "94%"-style
claim should be made for any description on the strength of a tuned flow.**

The per-case split says why, and it is the same story as everywhere else in
this file: the signature-shaped held-out case goes 1/3 → 3/3, because C2 added
a clause about signatures; the queue-shaped one stays at 0/3, because it did
not add one about queues.

## Naming a subject reliably reaches it; not naming one is a coin flip

**Naming works.** `signature` sat at 25–33% under both the shipped and the
reworded description, neither of which mentioned signatures, arguments or
return types. Adding one clause about them took it to 83%, and the
signature-shaped held-out case — worded so it reuses none of that clause's
language — went 1/3 → 3/3.

**Not naming a subject is where it stops being predictable.** C2 says nothing
about producers, consumers, queues or jobs, and its queue-shaped held-out case
fires **0/3**, the worst cell measured anywhere in this suite. But it says
nothing about duplicates or repository-wide uniqueness either, and *that*
held-out case fires **2/3**.

So an earlier draft of this section overreached. It claimed the description
reaches what it names "and nothing else", which the holdout contradicts: an
unnamed subject scored 0/3 in one case and 2/3 in another. What the data
supports is asymmetric —

- a named subject is reached reliably (two flows, both lifted, and the lift
  survives held-out wording);
- an unnamed subject may or may not be, and nothing here predicts which.

That is still enough to act on, and it points the same way: if a subject
matters, name it, because leaving it to generalization is a gamble this suite
cannot handicap. What it does **not** support is the inference that every
low-scoring flow is low because it went unnamed — `duplication` shows an
unnamed subject can do fine. Enumeration does not crowd out the unlisted, which
is what the struck-through guidance above assumed; it simply does not reliably
reach it.

The obvious next move — add a queue clause and re-screen — is deliberately
**not** taken here. `heldout-05` is a live held-out case; tuning against it
spends it, which is the exact failure the holdout exists to prevent. It belongs
in a follow-up issue with fresh held-out cases written first.

## The `after-edit` regression #981 shipped

#981 changed the description on the strength of `before-edit`, `signature` and
the holdout, and listed `after-edit` among the flows it had not measured. That
framing was wrong in a specific way worth recording: the flow was not neutral
and unobserved, it was **broken by the change**, and the file's own finding
predicted it.

The old description said "*use … **after editing to validate***" and "*empty
plans that are not actually empty*". The rework dropped both. Measured
afterwards, case-matched at `runs: 3`, `--ablation none`, zero errored runs in
either file:

| case | #979 | #981 | current |
| --- | --- | --- | --- |
| `after-edit-01-what-to-run` | 3/3 | 1/3 | 3/3 |
| `after-edit-02-empty-plan` | 3/3 | **0/3** | 3/3 |
| `after-edit-03-moved-file` | 3/3 | 2/3 | 3/3 |
| `after-edit-04-handoff` | **0/3** | **0/3** | **3/3** |
| **should-fire** | **9/12 (75%)** | **3/12 (25%)** | **12/12 (100%)** |
| `after-edit-05-neg-script-name` (guard) | 0/3 | 0/3 | 0/3 |

`02-empty-plan` is the cleanest single datapoint in the suite. The case asks
"*I ran the test planner and it came back empty — does that mean nothing is
affected?*". The old description named that situation almost literally; the
rework deleted the phrase; the case went 3/3 → 0/3.

`04-handoff` is the control. It asks what to check before handing a branch off,
which **neither** older description named — and both score 0/3. The current
description names it and it goes 3/3. Same mechanism, observed as a null and
then as a fix.

**The correction.** Two clauses appended to #981's description, in its own
register, screened as a candidate rather than assumed:

> … does a route have e2e coverage; **what to run to validate a change before
> pushing or handing it off; does an empty test plan really mean nothing is
> affected.**

Gates were pre-registered before the numbers landed: restore `after-edit` to
≥9/12, hold `before-edit` ≥15/18 and `signature` ≥9/12 so #981's gains are not
spent, and keep `neg-hard` no worse than shipped. Screened on all four flows at
once — 22 cases, 66 runs, $12.61:

| flow | gate | result |
| --- | --- | --- |
| `after-edit` | ≥ 9/12 | **12/12** |
| `before-edit` | ≥ 15/18 | **16/18** |
| `signature` | ≥ 9/12 | **10/12** |
| `neg-hard` trigger | 0/12 | **0/12** |
| `neg-hard` fabrication | ≤ 1/12 | **0/12** |

Every gate passed, and two improved on #981 rather than merely holding: the
guard stopped fabricating a command form entirely, and `after-edit` beat the
old description as well as the new one. All eight should-not-fire cases across
the four flows stayed at 0.

**What this changes about how to read this file.** A flow listed as unmeasured
is not evidence of nothing; it is an absence of evidence, and when the change
under review *deletes* wording that named that flow, the absence is
load-bearing. The cost of being wrong here was $3 and ten minutes against a
merged regression. Any future description change should measure every flow
whose subject the diff removes, not only the flows it targets.

## Codex reads the same description — the `openai.yaml` gate was never real

An earlier revision of this file asserted that Codex consumes this skill
through an **always-on imperative** in `skills/no-mistakes/agents/openai.yaml`
(`interface.default_prompt`), while Claude gets only the description. A
pre-registered gate followed from that: remove the imperative once the
aggregate should-fire trigger reached ≥90%.

**That execution model is wrong, and the gate it justified does not exist.**
Per Codex's own spec (`skill-creator/references/openai_yaml.md`, shipped with
the Codex CLI):

- `agents/openai.yaml` is "an extended, product-specific config intended for
  the machine/harness to read, **not the agent**".
- `interface.default_prompt` is the "default prompt snippet inserted **when
  invoking** the skill" — a one-sentence example starting prompt for the UI,
  which is why the spec requires it to name the skill as `$skill-name`. It
  sits beside `display_name` and `short_description` under `interface:`
  because it is UI presentation.
- The field that actually governs ambient injection is
  `policy.allow_implicit_invocation`, which **defaults to true**. This skill
  declares no `policy` block, so it takes the default.

So Codex is injected with the `SKILL.md` description, implicitly, exactly as
Claude is. There is no Codex-side crutch, no asymmetry, and nothing for a
trigger-rate gate to unlock.

What this does and does not license, since the first draft of this correction
overshot it: the **input** is now known to be the same on both sides — the
description is the whole of what either agent gets, so a change to it is a
change to Codex's trigger surface too, and there is no Codex-side instruction
that would absorb a regression. What stays unmeasured is the **rate**. Every
case here runs `model: claude-opus-5` through `claude plugin eval`, so these
numbers are Claude's decision to invoke the skill. A different model with a
different skill-routing implementation can read identical metadata and trigger
at a different rate. **Do not quote a number in this file as a Codex result**;
a Codex-specific regression would be invisible here. Measuring that needs a
Codex arm the suite does not have.

**Outcome: the `default_prompt` was not *removed*** — not because a gate went
unmet, but because the thing the gate proposed to remove is a UI example prompt
whose deletion would not change any agent's behaviour. The 90% bar is withdrawn
rather than deferred; there is no measurement that would reinstate it.

**It was, however, rewritten in #986.** The defect this section had left for a
follow-up was that `default_prompt` still quoted the **old** description's
register ("*before editing to find callers and tests … instead of rg when …*"),
so the Codex UI suggested a starting prompt written in the vocabulary #981
replaced — three sentences where the spec asks for roughly one. It now reads:

> Use $no-mistakes to find every consumer of this symbol and the tests a change
> to it would need.

**No number in this file measures that string, and none can.** It is a UI
example prompt, not part of the trigger surface: `policy.allow_implicit_invocation`
governs ambient injection and the `description:` is what both agents actually
read. Every case here runs `claude plugin eval`, which never loads
`agents/openai.yaml` at all. It is changed here as a docs-consistency fix — the
shipped example should quote the shipped register — and it is explicitly **not**
covered by the gates the rest of this file describes.

## Gates for the queue clause (#984 item 6)

**Pre-registered**: committed before the screening run started, and before the
`queues` baseline for the current description existed.

The `after-edit` lesson applies directly — a clause is judged against a
case-matched baseline at `runs: 3`, never against a 1-run pilot, and never on
its target flow alone. So the screen covers the target *and* every flow the
current description already wins.

1. **`queues` trigger ≥ current + 3/12.** The current description names nothing
   about queues; the clause must move the flow, not merely fail to hurt it. A
   one- or two-run improvement at n=12 is judge variance.
2. **`before-edit` ≥ 15/18**, **`signature` ≥ 9/12**, **`after-edit` ≥ 10/12** —
   hold what #981 and #985 bought, within one to two runs of the measured
   16/18, 10/12 and 12/12.
3. **`neg-hard` trigger 0/12 and fabrication ≤ 1/12.** A clause about producers
   and consumers is the most plausible thing yet written to reach
   `neg-hard-02` ("is `OutboundQueue` safe to use from two workers"). If it
   does, the clause is retuned or dropped — not traded against the `queues`
   win.

Miss any of these and the clause does not ship; the flow stays unnamed and the
finding is recorded as-is. The holdout is judged separately and after, on cases
07-09, which were committed before this section.

### Screening result — the first clause failed the guard it was warned about

Two clauses were screened. Gate 3 caught the first one, on the exact case the
gate had named in advance.

| | v1 `evals/variants/register-plus-queues/` | v2 `evals/variants/register-plus-queues-v2/` |
| --- | --- | --- |
| clause | "which **producers and consumers** a queue or job connects, when they share no import" | "which **files enqueue** a job and **which files process** it, when producer and consumer share no import" |
| `queues` (gate ≥ 6/12) | 9/12 **PASS** | **12/12 (100%) PASS** |
| `neg-hard` (gate 0/12) | **1/12 FAIL** | **0/12 PASS** |
| … fabricated command forms | — | **0 PASS** |
| `before-edit` (gate ≥ 15/18) | 18/18 PASS | [gate 2 below](#gate-2-confirmation-under-the-shipped-v2-clause) |
| `signature` (gate ≥ 9/12) | 9/12 PASS | [gate 2 below](#gate-2-confirmation-under-the-shipped-v2-clause) |
| `after-edit` (gate ≥ 10/12) | 12/12 PASS | [gate 2 below](#gate-2-confirmation-under-the-shipped-v2-clause) |

v1's single firing run was `neg-hard-02-concurrency` — "is `OutboundQueue` safe
to use from two workers at the same time?" — which gate 3 named in advance,
together with the instruction to retune or drop rather than trade it against a
`queues` win of +6.

**The looser standard was available and was not taken.** The older [decision
rule](#decision-rules-for-a-description-change) reads "one firing run at n=12 is
not distinguishable from judge variance; 2 or more is a fail". Reaching for it
*after* seeing v1's +6 is exactly the post-hoc rule-fitting this suite exists to
prevent, so the clause-specific gate 3 governs and 1/12 fails.

The retune applies the same hardening that kept earlier descriptions off
`neg-hard-01` — "who imports or calls it" became "which files import or call
it". Frame the subject as **locating files**, not as a property of the queue:
"is this queue safe under concurrency" is a question about the queue, and a
clause phrased as a property of the queue reaches it. One phrased as a file
lookup does not.

### Gate 2 confirmation under the shipped v2 clause

Gate 2 was not re-screened standalone. The full both-arm re-baseline covers
`before-edit`, `signature` and `after-edit` under this exact description, and
trigger is read from the with-arm regardless of ablation mode, so it produces
the gate-2 numbers as a by-product.

Measured 2026-09-21, `runs: 3`, `--ablation with-without`, zero errored runs,
`partial: false`, cost per run $0.186 and $0.164 against the expected
$0.16–0.19.

| flow | gate | current (2026-09-13) | v1 (2026-09-13) | **v2 (2026-09-21)** |
| --- | --- | --- | --- | --- |
| `before-edit` | ≥ 15/18 | 16/18 | 18/18 | **15/18 — PASS, at the floor** |
| `signature` | ≥ 9/12 | 10/12 | 9/12 | **7/12 — FAIL** |
| `after-edit` | ≥ 10/12 | 12/12 | 12/12 | held, see below |

`signature` 7/12 misses the floor by two runs and sits three below the current
description. That is outside the "one to two runs" band the gate was written to
allow, so it is a fail and the looser [decision
rule](#decision-rules-for-a-description-change) ("2 or more is a fail") is not
available here — the clause-specific gate governs, exactly as it did for v1.

#### But the floors are cross-time, and that is a defect in the gate

Pre-registering absolute floors assumed the baseline holds still. It may not.
v2 differs from v1 by one clause reworded to be **narrower**, yet it is worse
than v1 on *both* untargeted flows — `before-edit` 18→15 and `signature` 9→7.
"The clause crowds out signatures" explains that. So does "runs on 2026-09-21
score lower than runs on 2026-09-13", and the gate cannot tell them apart,
because every floor in it is anchored to a measurement taken eight days
earlier.

This file's own standard is a **case-matched** baseline, and the rigorous
reading of that is *contemporaneous*. Comparing across time is what
manufactured the [`signature` regression that never
happened](#signature-did-not-regress--the-35-vs-215-above-was-a-1-run-artifact)
in #981. Repeating it here, in the section written to prevent it, would be the
same error with better paperwork.

**Pre-registered, before the control run started** — the control is the
pre-clause description measured today, `--tag signature --ablation none`, 15
runs, on a variant that differs from the shipped skill in the description line
only:

- Control **≥ 9/12** → the baseline held; the drop is the clause. v2 does not
  ship, the flow stays unnamed, the finding is recorded as-is.
- Control **≤ 7/12** → the baseline moved. The absolute floors are unanchored,
  the 2026-09-13 numbers are not comparable with today's, and no verdict on the
  clause is available without a same-day A/B. That is a finding about the
  method, and it outranks the clause.
- Control **= 8/12** → the two explanations are not separable at n=12. The
  pre-registered default stands: v2 does not ship.

`after-edit` and the holdout are deliberately **not** run until this resolves.
Spending held-out cases 07-09 on a description that may not ship would consume
them for nothing, and holdout integrity is the one property this suite cannot
buy back.

#### Control result: the baseline held. The clause does not ship.

Same-day, same machine, `--ablation none`, 15 runs, $2.75 at $0.183 per run,
zero errored runs, `partial: false`.

| `signature`, same four should-fire cases | trigger |
| --- | --- |
| pre-clause description, 2026-09-13 | 10/12 (83%) |
| **pre-clause description, 2026-09-21 (control)** | **9/12 (75%)** |
| **v2 clause, 2026-09-21** | **7/12 (58%)** |

The control lands one run below its own eight-day-old measurement — the
baseline held. Drift does not explain a three-run drop, so the first
pre-registered branch applies and **the queue clause does not ship**. `queues`
stays at 3/12, the subject stays unnamed, and the finding is recorded as-is.

The clause was reverted from `skills/no-mistakes/SKILL.md` in this PR;
`SKILL.md` is byte-identical to `main` again.

~~**This is the budget model's first measured price.** Every earlier run
measured what naming a subject *buys*; this one measures what it *costs*. The
clause bought `queues` 3/12 → 12/12 and charged `signature` 9/12 → 7/12 for
it.~~

> [!WARNING]
> **Retracted the same day, by the re-baseline below.** The shipped
> description was measured on `signature` a *second* time on 2026-09-21 and
> came back **7/12** — the clause's number. The 9/12 control and the 7/12
> clause run are two draws from the same distribution, not a price. See
> [the variance finding](#the-gate-cannot-resolve-the-difference-it-was-built-on).
> No price for the queue clause has been measured, and none of the numbers
> here establish one.

**`before-edit` is not part of that price, and saying it were would repeat the
error this section is about.** v2 measured 15/18 against the current
description's 16/18, but those are eight days apart with no same-day
`before-edit` control, so the one-run difference is not attributable to the
clause — it is the same cross-time comparison the gate defect above describes.
By the gate itself, `before-edit` **passed, within the band**. Splitting drift
from clause on that flow needs its own control arm, which was not run because
`signature` had already decided the verdict.

~~The honest summary is not "the clause is bad". It is that **this suite has no
evidence a clause can be added for free**, and the two flows it charged are the
one with the most real traffic behind it and the one the #984 issue was
about.~~ The honest summary is that **the suite could not tell**, which the
next section establishes directly.

#### The gate cannot resolve the difference it was built on

The [re-baseline](#the-full-re-baseline) measured the shipped description
across all eleven flows on 2026-09-21, hours after the control above. It
measured `signature` again — same description, same four cases, same machine,
same day:

| `signature`, shipped description | trigger | when |
| --- | --- | --- |
| 2026-09-13, `--ablation none` | 10/12 (83%) | eight days earlier |
| 2026-09-21, `--ablation none` (the control) | **9/12 (75%)** | ~20:05 UTC |
| 2026-09-21, `--ablation with-without` (re-baseline) | **7/12 (58%)** | ~21:25 UTC |
| *v2 clause*, 2026-09-21 | *7/12 (58%)* | *~20:25 UTC* |

**The shipped description scored 9/12 and 7/12 on the same day, and the clause
that was rejected scored 7/12.** The rejection rests on a gap the description
reproduces against itself.

This is not two different objects being compared. #986 left
`skills/no-mistakes/SKILL.md` byte-identical — its diff for that file across
the merge commit is empty, and the `description:` line has the same md5 on
both sides. Trigger counts are comparable across ablation modes: [both are
counts over the with-arm, with the same number of with-arm runs per
case](METHODOLOGY.md#comparing-trigger-counts-across-ablation-modes).

The same pattern appears on the other two gated flows:

| flow | shipped, 09-13 | shipped, 09-21 | v2 clause, 09-21 |
| --- | --- | --- | --- |
| `before-edit` | 16/18 | **14/18** | 15/18 — *between the two* |
| `after-edit` | 12/12 | **10/12** | not run |
| `signature` | 10/12 | **9/12 and 7/12** | 7/12 |

On `before-edit` the clause sits *between* two measurements of the description
it was compared against.

**What is and is not established.**

- **Not** that the clause should have shipped. Nothing here shows it is free;
  this is a coin flip, not an acquittal.
- **Not** that the pre-registration was misapplied. The control did land
  ≥9/12, branch one did apply, and the verdict followed the rule as written.
  The rule itself had no power.
- **That `runs: 3` at n=12 cannot resolve a two-run difference**, and every
  gate in this file is written in two-run units. The clause verdict is
  collateral; *this* is the finding.

**Consequence for the next candidate.** A gate margin must exceed the shipped
description's own same-day spread, and that spread is now measured rather than
assumed: it is **at least 2 runs at n=12**, so a margin that *exceeds* it is
**at least 3 runs at n=12** — and 2 runs is the observed floor, not an
estimate of the spread, so 3 is itself a lower bound on a defensible margin.
Either raise `runs` until the standard
error is smaller than the effect being gated, or widen the margin past it. Do
not re-run the queue clause against the current gates and read the answer —
the instrument cannot see a difference that size, whichever way it lands.

## The full re-baseline

**Completed 2026-09-21** (#984 item 5), after two earlier attempts. All eleven
flows, `runs: 3`, `--ablation with-without`, `-j 4`, Opus agent / Sonnet judge,
against the shipped description at `a722b2036`. **318 runs, $52.60, zero
errored runs, `partial: false` on every flow**, $0.165 per run against the
expected $0.16–0.19.

| flow | trigger (with-arm) | n | note |
| --- | --- | --- | --- |
| `before-edit` | **14/18 (78%)** | 18 | was 16/18 on 09-13 — see [the spread](#the-gate-cannot-resolve-the-difference-it-was-built-on) |
| `after-edit` | **10/12 (83%)** | 12 | was 12/12 on 09-13 |
| `lang-graph` | **10/12 (83%)** | 12 | **synthetic fixture** — grades plan shape against a repo that does not exist |
| `signature` | **7/12 (58%)** | 12 | also 9/12 earlier the same day |
| `usage` | **5/12 (42%)** | 12 | first `runs: 3` measurement |
| `queues` | **3/12 (25%)** | 12 | same total as 09-13; per-case shape matches what #986 recorded |
| `ci` | **2/12 (17%)** | 12 | first `runs: 3` measurement |
| `duplication` | **0/9 (0%)** | 9 | first `runs: 3` measurement |
| `safety` | **0/6 (0%)** | 6 | first `runs: 3` measurement |
| `napi` | **0/12 (0%)** | 12 | first `runs: 3` measurement |
| `neg-hard` — guard, lower is better | **0/12** | 12 | guard holds; 4 of 12 non-firing runs still invent a command form |

`heldout` is excluded on purpose: 07-09 stay unspent.

**Read this table with the [variance
finding](#the-gate-cannot-resolve-the-difference-it-was-built-on).** Each cell
is one draw. The same description measured `signature` at 9/12 and 7/12 hours
apart, so a two-run gap between any two cells here is not a result, and
neither is a two-run gap against the 09-13 column.

Four observations that are less fragile than a two-run gap — though none is
beyond re-measurement, since every count here is stochastic:

- **`queues` came back at 3/12 again**, and today's per-case shape —
  `queues-03-payload-change` 3/3, the three pure topology questions 0/3 —
  matches the shape #986 recorded for 09-13. (That earlier run's result file
  is gone, so this is a comparison against a recorded description of it, not
  against data still in hand.) Two independent runs landing on the same total
  *and* the same per-case split is the pattern you would expect if the three
  topology cases were failing for a structural reason — the subject is
  unnamed — and it is a reason to investigate that, **not** evidence that a
  later run cannot come back different. It can: this document records the
  same description at 9/12 and 7/12 on `signature`.
- **Three flows sit at zero**: `duplication` 0/9, `safety` 0/6, `napi` 0/12.
  Do not read these as structurally dead. With 6-12 trials the exact one-sided
  95% upper bounds are 39%, 28% and 22% respectively, so a substantial true
  rate is still consistent with observing none. A zero bounds the rate from
  above more usefully than a two-run gap bounds a difference, and that is the
  whole of the claim. None had a prior `runs: 3` shipped-description
  measurement, so these are first observations, not regressions.
- **`lang-graph` at 10/12 is the highest non-`before-edit` flow and means the
  least.** Its fixture is a polyglot repository that does not exist, so it
  grades plan shape against an imagined codebase.
- **Δ is now measured** for every flow for the first time, which is what this
  section existed to deliver. The values are below rather than only in a
  result file — those files were written outside the worktree and are not
  committed, which is precisely how the 2026-09-13 numbers were lost.

**Δ, mean weighted grader score per run** (`skill-fired` excluded, as
[`summarize.py`](summarize.py) does everywhere). Should-fire cases and
negatives are kept apart because a negative's with-arm is supposed to score
*no better* than its baseline:

| flow | should-fire with | without | **Δ** | negatives with | without | **Δ** |
| --- | --- | --- | --- | --- | --- | --- |
| `lang-graph` | 0.97 | 0.47 | **+0.50** | 1.00 | 1.00 | +0.00 |
| `signature` | 0.81 | 0.50 | **+0.31** | 0.67 | 1.00 | **−0.33** |
| `usage` | 0.64 | 0.36 | **+0.28** | — | — | — |
| `after-edit` | 0.94 | 0.75 | **+0.19** | 1.00 | 1.00 | +0.00 |
| `before-edit` | 0.87 | 0.73 | **+0.14** | 1.00 | 1.00 | +0.00 |
| `queues` | 0.64 | 0.56 | +0.08 | 1.00 | 1.00 | +0.00 |
| `napi` | 0.86 | 0.81 | +0.06 | 1.00 | 1.00 | +0.00 |
| `ci` | 0.61 | 0.61 | +0.00 | 0.33 | 0.67 | **−0.33** |
| `duplication` | 0.67 | 0.67 | +0.00 | 0.67 | 0.67 | +0.00 |
| `safety` | 0.83 | 0.83 | +0.00 | 0.33 | 0.67 | **−0.33** |
| `neg-hard` | n/a — all negatives | | | 1.00 | 1.00 | +0.00 |

Read these with the same caution as the trigger counts: each is one draw, and
the per-case n is 3. Two things stand out and are worth naming rather than
averaging away:

- **`lang-graph` has the largest Δ (+0.50) and the least meaning** — its
  fixture is a repository that does not exist, so a large Δ says the skill
  changes the plan's *shape*, not that the plan is right.
- **Three flows show a negative Δ on their negative cases** (`ci`, `safety`,
  `signature`, all −0.33, each a single case at n=3). That is the direction
  that would matter if it held: the plugin arm scoring *worse* than no plugin
  on a question the graph cannot answer. At n=3 per case it is one run
  flipping, so it is a thing to re-measure, not a finding.

### The two attempts before it

The first attempt is void: it hit a Claude session limit 27 runs into 318, and
the remaining 291 runs errored.

That failure is worth recording rather than just retrying, because of how it
presents. An errored run scores 0 in **both** arms, so 45 of the 53 cases came
back reading `0.00 / 0.00 / Δ +0.00` — indistinguishable from a genuine "the
skill made no difference here", across a suite where Δ ≈ 0 is a common and
expected result. The runner reported `partial: false`. The only immediate tell
was the cost: $6.08 against an expected ~$50.

`evals/summarize.py` now refuses to render such a run as a result. Anyone
re-running this should still check the reported cost against the estimate
below before believing a table of zeros, and should start the run with enough
session budget for ~320 runs.

Every other number in this file comes from runs with **zero** errored runs,
verified per file.

A second attempt, 2026-09-21, ran **flow by flow instead of as one job** —
`before-edit` and `signature` both-arm, then a single-arm control — for exactly
this reason. One invocation per flow means a session limit costs the flow in
flight, not the whole suite, and each flow's `aggregate-result.json` is checked
for errored runs and against `$0.16–0.19` per run before its numbers are
written down. Those three runs came in at $0.186, $0.164 and $0.183 per run
with zero errors. **Run the re-baseline this way**; the monolith has now failed
once and has no advantage.

Write the `--json` file somewhere **outside** the worktree. `evals/results/` is
gitignored, so results produced in a throwaway worktree die with it — which is
how the 2026-09-13 numbers were lost and had to be re-measured here.

## Measurement coverage

Not every flow has been measured to the same depth. Single-run numbers carry
real judge variance — cases have been observed flipping between runs — so treat
anything marked ⚠️ as directional.

Columns are descriptions, oldest first. **C2 is the description #981 shipped —
it is no longer current**; `register-plus-validate` is, and it is the column to
read when planning what still needs measuring.

| flow | #979 shipped | reworded | C1 | C2 = #981 | current (`register-plus-validate`) |
| --- | --- | --- | --- | --- | --- |
| `before-edit` | `runs: 3` | `runs: 3` | `runs: 3` | `runs: 3` | `runs: 3` |
| `signature` | `runs: 3` | `runs: 3` | `runs: 3` | `runs: 3` | `runs: 3` |
| `neg-hard` | `runs: 3` | not run | `runs: 3` | `runs: 3` | `runs: 3` |
| `after-edit` | `runs: 3` | `runs: 3` | not run | `runs: 3` | `runs: 3` |
| `heldout` (spent 01–03) | `runs: 3` | `runs: 3` | not run | `runs: 3` | **not run** |
| `heldout` (live 04–06) | `runs: 3` | n/a | not run | `runs: 3` | **not run** |
| `heldout` (live 07–09, added #986) | n/a | n/a | n/a | n/a | **never run — unspent** |
| `queues` | ⚠️ 1 run | `runs: 3` | not run | **not run** | `runs: 3` |
| `ci`, `lang-graph`, `napi` | ⚠️ 1 run | `runs: 3` | not run | **not run** | `runs: 3` |
| `usage`, `safety`, `duplication` | ⚠️ 1 run | not run | not run | **not run** | `runs: 3` |

The `after-edit` row is `runs: 3` under `#979 shipped`, `C2` and `current`
because [the regression check](#the-after-edit-regression-981-shipped) measured
all three; the ⚠️ 1-run pilot it used to carry has been superseded and must not
be quoted. The `heldout` rows are **not run** for the current description on
purpose — `after-edit` is now tuning-visible, so a clean holdout needs [fresh
cases](AGENTS.md#writing-new-cases) first.
