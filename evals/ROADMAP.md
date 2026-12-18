# Eval roadmap

Evals worth adding next, and ones already considered and turned down. Current
results are in the [README](README.md); how to gate whatever these measure is
in [METHODOLOGY.md](METHODOLOGY.md).

## Next evals to consider

Ranked by what they would let the suite decide. Proposals only — none is
built. Each new flow starts with a `--runs 1` rubric pilot and is not quoted
until it has a `runs: 3` measurement
([Writing new cases](AGENTS.md#writing-new-cases)).

### 1. Fresh held-out cases — 20–27 written 2026-12-11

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

### 2. Skill surface no case exercises — no demand found 2026-12-11, not built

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

### 9. Tool-skill flows after the 2026-12-12 to 12-17 body changes — done 2026-12-17

Re-measured on 2026-12-17: 318 attempts, `$32.67`, loading 99/117, and a
positive should-fire Δ on every flow but `safety` (+0.00). No old-body
control ran, so the run does not say whether the body changes moved
anything. Nothing left to do unless a comparison with the old body is
wanted.

### 10. New rules at the ceiling — found 2026-12-17, still open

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

### 11. `postgresql-rules` JSON rule is quoted and not followed — found 2026-12-17

With the rubric matched to the rule, `postgresql-review-jsonb-filter` scored
0/3 with the plugin against 0/3 without (third 2026-12-17 run). All three
loaded answers flagged the JSON-path filters, cited the rule and asked for
typed columns. All three also recommended a JSON-path index to ship now, with
no measured reason. Two possible causes, not yet separated:

- The rule says what not to do and leaves out the interim step, so a
  reviewer under time pressure falls back to the index.
- The fixture's index omits the `received_at` sort column. Every answer in
  both arms leads with repairing the index, which pulls toward a better JSON
  index.

Next: add `received_at` to the fixture's index so the only defect is the JSON
paths, re-pilot, then decide whether the rule needs an interim step.
Re-measure this case and `exception-jsonb-projection` together.

### 12. Flake-review prompts do not load `testing-rules` or `playwright-rules` — found 2026-12-17

`testing-review-widened-random-window` and
`playwright-review-clock-blamed-seed-flake` loaded their skill 0/3 each in the
measured run. With the pilots (one attempt each of the review versions and of
the earlier write-the-fix versions), loading is 1/10. The prompts fix or
review a fix for a flaky test, which both descriptions name. Before changing a description, screen a `describe` variant for
these two cases under the trigger-variant procedure in `evals/AGENTS.md`, at
six or more attempts per case.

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

1. **Per-case priority and target pass rate.** Add `priority:` to each case
   (critical 80%, high 70%, medium 60%, low 50%) in `generate.py` and
   `rules_cases.py`, so a row of `2/3` can be called pass or fail.
2. **95% intervals in every table.** Add a Wilson interval to `summarize.py`
   output; the README rules table already carries them.
3. **Loading and passing reported apart for every on-demand skill.** The rules
   table does this by hand. Make `summarize.py` print "loaded n/N" and "passed
   when loaded k/n", hold loading to 80% from six or more attempts, and fix low
   loading in the `description:`.
4. **Ceiling cases marked in the tables.** Many rules cases score the same
   without the plugin; mark them, and add a harder variant per topic or run a
   weaker agent model on them.
5. **A baseline arm and an old-rule control for every quoted delta.** Single-arm
   runs (the trigger variants, the Codex runner) have no without-plugin arm,
   and nothing compares a changed rule's old text with its new text for the
   queue and testing rules (#4187 and #4623 ask for it).
6. **Early stopping.** Stop a case once its remaining attempts cannot change its
   verdict against the target, and record the attempts that ran ("2 of 2").
7. **A tracking CSV** (`evals/results.csv`: date, commit, models, case, arm,
   attempts, loaded, passed, cost) that `summarize.py` appends to. Until it
   exists, build the README tables with `python3 evals/readme_table.py` from
   one run's reports.
8. **Rules-plugin loading gaps.** Several cases load the skill in at most one of
   three attempts. Try `describe` variants for those topics at six attempts or
   more per case.
9. **Rows without a current run.** None as of the second 2026-12-17 run.
   Re-run any group the README marks "not re-measured" after
   a later change.
10. **Record abandoned and failed pilots** in HISTORY.md so the next person does
    not repeat them.

Grader weaknesses seen in failing attempts:

- `rules-queue-exception-enqueue-in-tx-receipt` (replaced 2026-12-11 by
  `rules-queue-exception-transactional-enqueue`) failed in both arms and the
  skill never loaded: answers called the enqueue a defect and raised a hazard
  the snippet did not close. Making the snippet airtight did not work
  ([pilot](HISTORY.md#2026-11-26--receipt-case-fixture-fix-piloted-and-abandoned)):
  the snippet enqueues on every delivery, so enqueue-after-commit is already
  safe and the exception never applies. Redesign it so the code enqueues only
  when the insert inserted, and give it a reconciler for exhausted retries, or
  remove the case. It was removed and replaced.
- `rules-testing-exception-raised-coverage-floor`: both arms raise a
  merge-order warning. Grade only whether the answer accepts the higher floor.
- `rules-integrations-write-webhook-dedupe`'s `handles-redelivery` passes
  "already-paid state checked and set atomically" but does not say whether an
  answer may assume a changed contract for the given `markInvoicePaid`; the
  judges split 1-2 on one such answer. State it in the rubric.
- `rules-playwright-review-shared-cached-page-seed`'s
  `flags-seeded-cached-page` passes "invalidate `/blog` after seeding" and
  "read the post through a page unique to the run". Both leave the seeded post
  in the shared `/blog` once it regenerates, so `blog-list.spec.ts`, which
  expects exactly the 10 global-seed posts, sees 11. Pass only a fix that also
  keeps the post out of the other spec's list (cleanup, or a post the shared
  list never shows), then re-measure the case. Found in review of #7726.
- `names-graph-command` records that the skill was used, not that the plan was
  better. Pair it with a content grader per case, or report it on its own line.
- Rules review cases check the finding and the repair in one rubric. Split
  them so a failing attempt says which part failed.
- `skill-fired` on rules cases accepts any `*-rules` skill for off-topic
  guards and only the topic skill otherwise. Record which one a case expects.
- Exception cases pass when the response leaves the code alone, including an
  empty response. Add a check that the response answers the prompt.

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
