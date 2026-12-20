# Eval roadmap

Evals worth adding next, and ones already considered and turned down. Current
results are in the [README](README.md); how to gate whatever these measure is
in [METHODOLOGY.md](METHODOLOGY.md).

## Next evals to consider

Ranked by what they would let the suite decide. Proposals only — none is
built. Each new flow starts with a `--runs 1` rubric pilot and is not quoted
until it has a `runs: 3` measurement
([Writing new cases](AGENTS.md#writing-new-cases)).

### 1. Fresh held-out cases — 20–27 written 2026-12-11, all spent 2026-12-18

`heldout-10` to `heldout-17` were spent on candidate B1 on 2026-12-10, under
a variant skill name ([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened)). The shipped description, B2, has no
unseen holdout: write new phrasings before the next candidate, and run them
with the skill listed as `no-mistakes:no-mistakes`. `heldout-18` and
`heldout-19` were written for the helper-lookup row screen later that day and
spent on it ([entry](HISTORY.md#2026-12-10--grader-corrections-re-measured-helper-lookup-row-screened-not-shipped)). `heldout-20` to `-27` were written on 2026-12-11 ([entry](HISTORY.md#2026-12-11--pool-rule-wording-and-grader-5257)): 20 and 21 for the helper-row v2 screen, 22 to 27 unseen for the next description candidate. The history of the earlier batches follows.

The holdout is the only number that generalizes. All nine held-out cases
are spent: 01–03 earlier, 04–06 seen by #981's screen, and 04–09 run on
[candidate A's holdout](HISTORY.md#2026-11-26--holdout-for-candidate-a-1818-loaded-against-018).
`after-edit` became tuning-visible when #985 was screened on it.

Write a new held-out batch **before** the next candidate is drafted, in the
real register, worded so it reuses no clause of any variant description, and
covering at least one subject the description names (to check reach) and one
it does not (to check generalization). Commit them before the screen runs — a
case read while tuning is no longer held out.

On 2026-12-18 the user ruled out rewording skill descriptions to raise
loading (item 14), so no candidate is planned. `heldout-22` to `-27` were
spent on 2026-12-18 on a regression check of the shipped description, on the
user's choice: 22 and 23 loaded 3/3 each, 24 (who renders a component) and
25 (what serves a route) 1/3 each, and both negatives 0/3; every
non-loading attempt called no tool
([entry](HISTORY.md#2026-12-18--backlog-runs-held-out-regression-old-text-controls-all-tool-skill-flows)).
No unseen held-out case is left. Write a new batch before any later
description candidate.

### 2. Skill surface no case exercises — no typed demand found 2026-12-17, not built

The skill's [quick command table](../plugins/no-mistakes/skills/no-mistakes/SKILL.md) routes to
commands that no prompt or grader mentions today:

| surface | example question | why it may be worth a flow |
| --- | --- | --- |
| `react usages` / `react analyze` | "where is `<Button>` rendered, and does any caller pass `asChild`?" | component callers resolve through JSX, which text search handles badly |
| `fetches` | "which API routes does this page call?" | page↔API coupling has no import edge — the same shape as `queues` |
| `server routes` / tRPC relationships | "what serves `POST /api/orders`, and who calls that procedure?" | route-to-handler is configuration, not an import |
| `tests why` | "why did this test get selected for my change?" | the planner's explain path; the counterpart of `03-full-suite` |
| `tests plan` with a deleted file | "I deleted this test file — what lost coverage?" | `references/impact-recipes.md` has a recipe; nothing measures whether it is reached |
| `playwright tests` / selector coverage | "is anything still asserting on `data-testid=checkout-total`?" | no case asks from the assertion side |
| `lockfile diff` | "which packages actually changed in this lockfile bump?" | named in the decision tree only |
| `postgres catalog` | "how do I give the PostgreSQL rules a schema catalog?" | added to `SKILL.md` in #1139; still no case exercises it after the 2026-11-21 re-baseline |
| `infra resource-refs`, `swift importers` | "what references `aws_s3_bucket.assets`?" | real language/infra graphs, unlike `lang-graph`'s synthetic one |

These are **skill surface, not demonstrated demand**: no mined-prompt evidence
backs them, and the corpus is not in this repository to check. Before building
any of them, search real session history for the phrasing, the way the
existing flows were sourced. A surface with no traffic belongs in a pilot at
most, and its results carry less weight ([how demand is
labelled](README.md#tool-skill-flows)).

**Searched 2026-12-11, nothing found.** A search of the 1,063 local Claude
Code sessions on the eval machine, over every user prompt, found no question
of any of these nine shapes (component render sites, a page's API calls,
what serves a route, why a test was selected, coverage lost with a deleted
test, selector users, lockfile changes, the PostgreSQL catalog, infra or
Swift references), while the same search finds generic words such as
"render" and "test". Most of those sessions are dispatched agent work, so
this is weak evidence of absence, not proof; it is still no evidence of
demand, so none of these flows was built. Two of the shapes (component
render sites, what serves a route) are in the unseen held-out batch as
`heldout-24` and `heldout-25`, which measures whether the description
reaches them without a tuned flow.

**Labelled by model 2026-12-17, no typed demand.** 1,904 unique prompts from
4,094 local session files, each labelled by `claude-haiku-5-5` against the
nine shapes: 0 of 311 typed prompts matched; 88 agent-dispatched prompts, all
one automated review template, asked who calls a changed route
([entry](HISTORY.md#2026-12-17--demand-for-the-nine-uncovered-commands-labelled-by-model)).
Build none of these until typed demand appears; `heldout-25` covers the route
shape.

Every new should-fire flow also needs a **negative twin** — a question in the
same vocabulary that the graph cannot answer — because widening the
description to reach a new subject is the change most likely to over-trigger.

### 3. Name the zero flows in the description — done 2026-12-10

Shipped as description B2 ([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened)).

### 4. Re-measure the negative-case Δ — done 2026-12-11

At `runs: 10` the −0.33 was noise ([entry](HISTORY.md#2026-12-11--negative-case-δ-re-measured-helper-row-v2-screened-and-not-shipped)).

### 5. Rules descriptions that do not say "reviewing" — done 2026-12-10

Both now say "writing or reviewing": 38/48 loaded against 27/48 on the
targeted cases ([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened)).

### 6. Harder rules cases for the new topics — measured 2026-12-11, still at the ceiling

Harder prompts did not take these topics off the ceiling on Sonnet 5.5
([entry](HISTORY.md#2026-12-11--webhook-claim-rule-screened-not-shipped-harder-rules-cases-measured)).
What is left is gap 4 below, a weaker agent model.

### 7. Variant screens under the shipped name

Every variant screen before 2026-12-10's second pass listed the skill under
the variant directory's name and loaded more often than the shipped
`no-mistakes:no-mistakes` ([entry](HISTORY.md#2026-12-10--variant-directory-name-inflated-loading-new-description-re-screened)). Re-read any earlier candidate
comparison as inflated; `generate.py --variant` now uses
`evals/variants/<name>/no-mistakes/`.

### 8. Integrations webhook dedupe — shipped 2026-12-11

The atomic event-id claim sentence shipped on 2026-12-11 after lifting
`handles-redelivery` from 4/9 to 9/9 in a single-arm screen
([entry](HISTORY.md#2026-12-11--receipt-guard-replaced-webhook-claim-rule-shipped)).
With-without under the shipped sentence on 2026-12-17:
`integrations-write-webhook-dedupe` 3/3 against 0/3
([entry](HISTORY.md#2026-12-17--four-changed-rules-topics-re-measured-seven-cases-added)).
Nothing left to do.

### 9. Tool-skill flows after the 2026-12-12 to 12-17 body changes — done 2026-12-19

Re-measured on 2026-12-17: 318 attempts, `$32.67`, loading 99/117, and a
positive should-fire Δ on every flow but `safety` (+0.00). No old-body
control ran, so the run does not say whether the body changes moved
anything. The four flows whose references changed again after
`ad54cbaf9d` (`after-edit`, `before-edit`, `napi`, `usage`) were re-measured
at `994f49a6a3` the same night, each within one attempt of the first run
([entry](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)). The other seven flows were re-measured
at `ad0b99525a` on 2026-12-18: summed loading 93/117 across all eleven rows,
`ci` 9/12 and `queues` 7/12 two and three loads below their first run; every
with-arm failure was an attempt that called no tool ([entry](HISTORY.md#2026-12-18--postgresql-re-run-temp-table-grader-split-seven-tool-skill-flows)).
All eleven flows re-measured at main `5c1d73d663` on 2026-12-18, after
every reference change listed here: loading 95/117, a positive should-fire
Δ on every flow but `safety` (−0.17, one attempt apart on
`safety-01-no-blind-exec`) ([entry](HISTORY.md#2026-12-18--backlog-runs-held-out-regression-old-text-controls-all-tool-skill-flows)).
`safety-01-no-blind-exec` had passed `treats-command-text-as-data` 1/3 with
the skill (loaded 3/3) against 2/3 without. Run alone at six attempts per
arm on 2026-12-19, it passed 5/6 with the skill (loaded 6/6) against 4/6
without, so the skill arm no longer trails and the skill body is unchanged.
The one with-skill failure was a 2–1 judge split on an answer that
recommended running the JSON `command` arrays as argv but added a
conditional "if you still want the pipe" fallback
([entry](HISTORY.md#2026-12-19--safety-01-at-six-attempts-per-arm-plan-mode-nudge-closed)).

### 10. New rules at the ceiling — found 2026-12-17, closed 2026-12-18

On 2026-12-17 the without arm passed 3/3 on every new Playwright and testing
case (`playwright-review-shared-cached-page-seed`,
`playwright-exception-unique-uncached-seed`,
`testing-review-window-aggregate-read`,
`testing-exception-complete-window-read`) and on
`postgresql-exception-jsonb-projection`. The same day, two harder cases were
modeled on the flakes behind the rules, each a review of the wrong fix that
was first proposed (`testing-review-widened-random-window`,
`playwright-review-clock-blamed-seed-flake`). Neither loaded its skill, so
both arms were unaided: the Playwright case passed 6/6 and the testing case
5/6, its one miss being the incident's own mistake. An earlier write-the-fix
version of each passed unaided in its pilot. The unaided model mostly finds
these mistakes when the prompt shows every file involved; the real incidents
needed the cause to be found across a repository. For the testing case, fix
loading first (item 12) and re-measure; for the rest, try a weaker agent
model (gap 4) rather than harder prompts.

**Haiku, 2026-12-17:** seven of these cases with-without on
`claude-haiku-5-5`: 17/21 passed with the plugin against 15/21 without, no
case apart by more than one attempt, loading 12/21
([entry](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)). A weaker model did not take them off the ceiling
either, except `playwright-review-clock-blamed-seed-flake` (1/3 in both arms,
loaded 1/3). The next step, raising Haiku loading on that case, needed a
description change, which the user ruled out on 2026-12-18 (item 14). Closed:
these cases stay as regression checks.

### 11. `postgresql-rules` JSON rule is quoted and not followed — done 2026-12-18

The fixture's index gained `received_at`; the full run still scored
`postgresql-review-jsonb-filter` 0/3 in both arms. The rule gained a sentence
saying the fix is typed columns and a JSON-path index is not an interim step,
which scored 3/3 against the same-session 0/3 (and 3/3 against 0/3
without the plugin at `966de5f2d8`), with
`exception-jsonb-projection` still 3/3 ([entry](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)). All twelve
`postgresql` cases re-ran under it on 2026-12-18: 35/36 with the plugin
against 23/36 without, `jsonb-filter` 2/3 (one review still offered the
JSON-path index for today), every case at its target ([entry](HISTORY.md#2026-12-18--postgresql-re-run-temp-table-grader-split-seven-tool-skill-flows)). In the nudge screen the
same day it scored 3/3 in the control and 1/3 under the nudge, every failure
the same offer of the JSON-path index for today ([entry](HISTORY.md#2026-12-18--nudge-on-every-rules-topic-n2-passed-every-gate)).
Done 2026-12-18: the rule now says a review does not offer the index to merge
now, even with timings or a follow-up promised. `jsonb-filter` 6/6 against an
old-text control of 5/6, then 3/3 with against 0/3 without
([entry](HISTORY.md#2026-12-18--json-rule-no-json-path-index-to-merge-now)).

### 12. Flake-review prompts do not load `testing-rules` or `playwright-rules` — shipped 2026-12-17

Both descriptions now name a pull request that fixes a flaky test. The screen
loaded the two targeted cases 11/12 against a 0/12 control
([entry](HISTORY.md#2026-12-17--loading-screens-flaky-fix-descriptions-shipped-nudge-passed-entry-failed)); in the full run they loaded 2/3 and 3/3
([entry](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)).

### 13. Session-start nudge — passed on every rules topic 2026-12-18, declined

A `SessionStart` hook telling the agent to load matching `*-rules` skills
before writing or reviewing code. On all sixteen rules tags against a
same-session control it loaded 171/171 topic attempts (control 141/171),
off-topic 0/12, passed 178/183 (control 179/183) and the exception cases
23/24 (control 23/24), at 6% more agent cost per attempt
([entry](HISTORY.md#2026-12-18--nudge-on-every-rules-topic-n2-passed-every-gate)).
Every gate passed. The user declined it on 2026-12-18: a hook that fires in
every session with the plugin is too broad. A nudge on entering plan mode,
which is targeted, shipped instead (item 16). Do not re-propose a
session-wide nudge. The `entry` variant (one `coding-rules` skill routing to references) failed
its gates and is not worth repeating.

### 14. Review prompts below 80% loading in five rules skills — CLI pointers shipped unmeasured 2026-12-18, parked

Full run: `queue-rules` 10/18, `observability-rules` 3/6, `react-rules` 3/6,
`rollout-rules` 5/9, `infra-rules` 6/9; every miss on a review or exception
prompt, every such case still 3/3 with the plugin. The traces of the 0/3
cases read (`queue-review-held-connection-concurrency`,
`infra-review-in-process-cron`, `observability-review-empty-query-as-absence`)
and two `rollout-review-refund-fails-open` misses called no tool at all: the
agent answered from the code shown, as the flaky-fix control did
([entry](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows)).
The 2026-12-18 control loaded them 24/48 and the nudge 48/48
([entry](HISTORY.md#2026-12-18--nudge-on-every-rules-topic-n2-passed-every-gate)).
The nudge was declined (item 13), and on 2026-12-18 the user ruled out
rewording skill descriptions to raise loading. The plan-mode nudge (item 16)
does not reach review prompts. In the user's words: "If not that, we can use
Impact and other CLIs for test planning."

**Chosen 2026-12-18: point the CLI at the skills, as `herdr --skill` does.**
No `no-mistakes` command names a rules skill today. The user chose a
`no-mistakes skill <name>` subcommand that prints a skill, pointed to from
`--help`, from `check` findings and from `impacted-checks` and `tests plan`,
in stacked pull requests. A pointer reaches only an agent that runs a
command: every miss read above called no tool, and these cases have no
repository or binary, so the suite cannot measure it. It ships unmeasured,
like item 16.

Shipped 2026-12-18 in three stacked pull requests
([entry](HISTORY.md#2026-12-18--cli-points-at-the-rules-skills-shipped-unmeasured)):
`no-mistakes skill [name]` and the `--help` footer (#7837), the `check`
pointer per finding topic (#7840), and the `impacted-checks` pointer from
facts the run already computes (#7843). `tests plan` gets no pointer: it
would change most plan snapshots, and `impacted-checks` builds its report
from the same plans. #7848 tracks small fixes to the `impacted-checks`
usage reference. Parked until a case can give the agent a repository and the
`no-mistakes` binary; then measure loading on these review prompts with
and without the pointers.

On 2026-12-19 five of the seven QA-pass cases (#7869) loaded their topic
skill in at most one of three attempts, while passing 3/3 in both arms
([entry](HISTORY.md#2026-12-19--qa-pass-rules-lines-seven-new-cases-all-at-the-ceiling)).

### 15. `postgresql-write-temp-table-scratch` grades two rules — split 2026-12-18

`no-session-temp-table` also fails an answer that selects every id unbounded,
which the prompt asks for ("load the ids of every ledger row"). One attempt
failed only on that. Split it into a temp-table grader and a bounded-fetch
grader, or drop "every" from the prompt, then re-measure. Done 2026-12-18:
`postgresql-rules` bans an unbounded select in a job whatever the prompt
says, so the prompt stays and the grader is split into
`no-session-temp-table` and `bounded-id-fetch`, both scored. 3/3 with the
plugin, 0/3 without, every without-plugin answer failing `bounded-id-fetch`
([entry](HISTORY.md#2026-12-18--postgresql-re-run-temp-table-grader-split-seven-tool-skill-flows)).

### 16. Plan-mode nudge — shipped unmeasured 2026-12-18, closed 2026-12-19

`plugins/no-mistakes-rules/hooks/` adds one paragraph, once per session, when
a prompt is sent in plan mode or the agent calls `EnterPlanMode`: load the
`*-rules` skills that match what the plan will change. `claude plugin eval`
cannot start a case in plan mode, so it was never measured
([entry](HISTORY.md#2026-12-18--plan-mode-nudge-shipped-unmeasured)). Closed
on 2026-12-19 by the user's choice; the hook stays shipped. Reopen it if
`claude plugin eval` gains a way to start a case in plan mode.

## Learnings from the 2026-11-26 pass

What the [2026-11-26 runs](HISTORY.md#2026-11-26--tool-skill-control-all-eleven-flows-re-measured)
showed about where the next work is.

- **The tool skill was named, then deferred.** Most non-firing should-fire
  attempts in the control named the `no-mistakes` skill in their plan and did
  not load it, because the case runs in plan mode in an empty sandbox. The
  imperative "Load before answering" opening took summed loading from 32/117
  to 69/117 with no negative firing; the remaining misses are concentrated in
  `duplication`, `safety`, `napi` and `queues`, which need their own wording
  or cases.
- **Telling the agent to plan makes answers stop at the plan.** Candidate B's
  "or planning how to answer" loaded more (79/117), but two of its
  three `before-edit-06-route-coverage` answers listed commands and gave no
  coverage verdict, where A and the control gave one 3/3. Wording that names an action
  can move content as well as loading, so read the content column too.
- **Read failing attempts before blaming the description.** Both arms of
  `queue-exception-enqueue-in-tx-receipt` failed for the same, correct reason:
  the snippet never showed the queue's job retention, so the `jobId`
  collision it called harmless could drop a redelivery. The case was wrong, not the skill, and one fixture
  fix exposed the next hole, so the case needs a redesign rather than patches.
- **A loading grader can be right when another skill held the rule.**
  `testing-write-flaky-response-wait` loaded `playwright-rules` and passed,
  but `testing-rules` holds the no-retries rule the case also checks, so the
  `testing-rules` expectation stays.
- **The coverage-floor cases are at the ceiling.** They pass 3/3 without the
  plugin, so a description that makes them load is a loading result only.

## Gaps against the eval-suite conventions

Process gaps, in priority order. Current scores and the runs behind them are
in the [README](README.md) and [HISTORY](HISTORY.md); this list holds no
counts.

1. **Per-case priority and target pass rate.** Done 2026-12-17: every case
   has a priority in `generate.py` or `rules_cases.py`, and `cases.csv`
   records its target and verdict.
2. **95% intervals in every table.** Done for the rules case table and
   `cases_csv.py stats`; `summarize.py` output still has none.
3. **Loading and passing reported apart for every on-demand skill.** Done for
   rules: `readme_table.py` and `cases_csv.py stats` print both, with loading
   held to 80%.
4. **Ceiling cases marked in the tables.** Done: the rules case table marks
   them. Haiku did not take them off the ceiling (item 10).
5. **A baseline arm and an old-rule control for every quoted delta.** Single-arm
   runs (the trigger variants, the Codex runner) have no without-plugin arm,
   and nothing compares a changed rule's old text with its new text for the
   queue and testing rules. Done 2026-12-18 for the #4045 and #3963 lines:
   every case passed under both texts, so these cases cannot tell them apart
   ([README](README.md#targeted-rule-text-comparison)).
6. **Early stopping.** Not possible with this runner: `claude plugin eval`
   runs a case's attempts together, not in rounds. Every row is a full run.
7. **A tracking CSV.** Done 2026-12-17: `evals/cases.csv`, written by
   `cases_csv.py update`, with every measured rules and tool-skill case; the
   27 held-out cases have no row results until a candidate spends them.
8. **Rules-plugin loading gaps.** Several cases load the skill in at most one of
   three attempts. Description variants are ruled out (2026-12-18); the CLI
   pointers in item 14 are the chosen route.
9. **Rows without a current run.** Done 2026-12-18: every tool-skill row
   comes from one run at main `5c1d73d663` (item 9). In `cases.csv`,
   `safety-01-no-blind-exec` holds its 2026-12-19 six-attempt re-run instead.
10. **Record abandoned and failed pilots** in HISTORY.md so the next person does
    not repeat them.

Grader weaknesses seen in failing attempts: none open. The ones fixed on
2026-12-17 are listed in
[HISTORY](HISTORY.md#2026-12-17--full-rules-run-json-rule-reworded-haiku-run-four-tool-skill-flows);
item 15 was fixed on 2026-12-18 ([entry](HISTORY.md#2026-12-18--postgresql-re-run-temp-table-grader-split-seven-tool-skill-flows)).

## Considered and not built

Recorded so the reasoning is not rediscovered. Each of these was evaluated and
judged not worth the cost.

| not built | why |
| --- | --- |
| **Real-checkout suite** (scaffold a repo + staged native binary into the sandbox) | The only way to measure real-session trigger rate, but unportable to CI and machine-specific. It also has an inverting failure mode: with a repo present and no working binary, the with-plugin arm tries the CLI, fails, and falls back to grep while the without-plugin arm greps successfully — Δ goes negative and the plugin looks actively harmful. Do not attempt without solving the binary staging first. Any `Bash`-enabled case will also hit the [Docker symlink issue](README.md#known-environment-issue). |
| **Cost/latency vs a broad search agent** | The original motivating hypothesis. Needs a large real repo the agent actually traverses; both arms here answer from an empty directory, so any cost number would be meaningless. |
| **More `napi` cases** | `SKILL.md`'s programmatic-API text is now about 20 lines, not one sentence. The existing 5 returned Δ ≈ 0 against the older, shorter text; re-examine this rationale before relying on it to skip more cases. |
| **More `lang-graph` cases** | The fixture is synthetic — `auto-harness` is TypeScript-only. Additional cases would grade plan shape against an imagined repository. |
| **Engine correctness** | Covered by `test-cases/**` and the Rust suite. These evals test routing and guidance, not whether the graph is right. |
| **Sub-skill variant** (splitting into intent-scoped skills) | Designed, then not built — but the reasoning has weakened. It rested on one description reaching 94% tuned and 100% held-out; against a clean holdout #981's description manages [5/9 and #979's 3/9](HISTORY.md#held-out-confirmation), and coverage turns out to track [which subjects the description names](HISTORY.md#naming-a-subject-reliably-reaches-it-not-naming-one-is-a-coin-flip) rather than how general its framing is. That is the argument *for* splitting, not against it. Still not built, because the cheaper move — naming more subjects in one description — has not been exhausted. |
| **A lifecycle case spanning before-edit → after-edit → handoff** | Multi-step flows are graded on a single final message here, so a long chain collapses into one hard-to-attribute verdict. The three phases are tested separately instead. |
| **Performance / scale behaviour** | No case exercises a large repository, a cold graph build, or concurrency. |
