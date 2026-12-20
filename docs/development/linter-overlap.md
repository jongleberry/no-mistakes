# When another linter covers the same code
<!-- cspell:words artipacked -->


For [#8006](https://github.com/jongleberry/no-mistakes/issues/8006), two built-ins
covered every positive line in their respective JavaScript samples. Teams can
use them alone if they accept the differences below. No removal is justified
by this sample.

## Plugin rules

We ran the checkout plugin through ESLint with the TypeScript parser and default
rule options on all 40 source files in the four corresponding directories under
`test-cases/eslint-snippets/fixture`. We compared original filenames and lines
in isolated copies with Oxlint 1.97.0 and Bun 1.5.0. Both used the same explicit
Oxlint config with the listed rules enabled, nested configs excluded and type
analysis enabled (ESNext modules and target, allowJs, checkJs and noEmit).
The [Oxlint rule catalog](https://oxc.rs/docs/guide/usage/linter/rules.html)
and Bun's bundled rule explanations describe the same targets here. Both tools
gave the following results. Counts exclude unrelated rules.

| Plugin                | External rule                                              | Saved cases and recommendation                                                                                                                                                                                                                                                                                                                 |
| --------------------- | ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `no-top-level-await`  | `node/no-top-level-await`                                  | **Substitute for a blanket ban.** Both catch all seven sites in `unsafe.mjs`, including the loop on line 3, and both declarations on lines 1 and 3 of `await-using.ts`. Keep ours for entry points. The built-ins also flag `safe.mjs` lines 7–8 and `await-using.ts` line 10 inside `if (import.meta.main)`. All allow function-local awaits. |
| `await-array-methods` | `typescript/await-thenable`                                | **Substitute with type information** if all non-thenable awaits are unwanted. Both find the same 11 positives across `asserted-alias.ts` (3, 6), `recall.mjs` (3–8), `shadowed-alias.mjs` (6, 13) and `unsuppressed.mjs` (2). The built-ins also flag the three suppressed samples. Keep ours for syntax-only runs.                            |
| `test-no-skips`       | Jest and Vitest `no-disabled-tests` and `no-focused-tests` | **Keep.** In `modifiers.ts` both catch 2, 5 and 9. Ours also catches 3–4, 6–8, 10–12 and 15, including conditional skips and captured context. In `playwright.ts` ours catches 3–7 and 9, the built-ins catch none. Conversely they flag `lookalikes.ts` line 15, which ours leaves alone.                                                     |
| `no-delete-property`  | `typescript/no-dynamic-delete`                             | **Keep.** Only ours flags the static `delete user.token` in `suppression-control.mjs`. The external rule targets computed keys. All leave the three suppression cases clean for this comparison.                                                                                                                                               |

A no-mistakes suppression controls only our diagnostics. Migrating requires a
separate review of suppressions even where the positive lines agree.

## Repository checks

We screened names and documented targets first. The table compares
`test-cases/rules/<rule>/fixture` roots with their saved configurations.
Pairs give finding counts for `fail` and `pass`, respectively. Counts describe
each tool's reporting unit, so matching totals alone would prove little.

| Rule                                   | External candidate                    | Evidence and recommendation                                                                                                                                                                                                                                                                   |
| -------------------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `github-actions-pinned-hash`           | zizmor `unpinned-uses`                | **Keep.** Both catch the tag and branch in `fail/.github/workflows/ci.yml`. Only ours rejects the two hashes with missing or invalid version comments. Both accept the final annotated hash.                                                                                                  |
| `github-actions-checkout-credentials`  | zizmor `artipacked`                   | **Keep.** 62/0 versus 27/4. Ours considers effective write permissions, including the inherited grant in `inherited.yml`, and risky checkout refs. Persistence alone can trigger the auditor.                                                                                                 |
| `github-actions-job-permissions`       | zizmor `excessive-permissions`        | **Keep.** 4/0 versus 3/3. Ours identifies each job inheriting write scopes in `inherited.yml` and `write-all.yaml`, including reusable calls. The audit also flags broad defaults in passing workflows.                                                                                       |
| `github-actions-script-expressions`    | zizmor `template-injection`           | **Keep.** 14/0 versus 15/17. Ours enforces the configured boundary for inline expressions, including composite steps. The auditor also reports expressions in the passing set.                                                                                                                |
| `github-actions-composite-step-schema` | actionlint syntax check               | **Keep.** 1/0. The failing composite declares a step timeout on line 7. Passing its manifest directly to actionlint produces missing workflow keys and an unexpected `runs` key. It cannot validate this manifest as a workflow.                                                              |
| `github-actions-download-integrity`    | zizmor offline audits                 | **Keep.** 24/0. No download verification finding in either set. The template warning on the failing set does not establish checksum verification.                                                                                                                                             |
| `postgres-no-add-column`               | Squawk opt-in `ban-add-column`        | **Keep.** In the [paired migration](../../fixtures/linter-overlap/migrations/001.sql) both flag line 3 and allow the constraint on line 2 under these rules. Only ours flags line 5 inside the procedural block. Squawk also flags the repository's explicitly allowed addition in `allowed`. |
| `postgres-identifier-length`           | Squawk `identifier-too-long`          | **Keep.** 22/0 versus 23/0. Squawk also flags a referenced name on line 7 of `long.sql`. With `configs/max-bytes-10.yml` ours rejects the 11-byte index in `max-bytes`, which Squawk accepts.                                                                                                 |
| `postgres-constraint-validate`         | Squawk `constraint-missing-not-valid` | **Keep.** Only ours flags `fail-missing`, where the migration adds a constraint with `NOT VALID` and never validates it. Both accept the paired validation in `pass`. Squawk checks the initial addition instead.                                                                             |

The [zizmor audits](https://docs.zizmor.sh/audits/) ran offline under the
auditor persona in 1.26.1. [Actionlint](https://github.com/rhysd/actionlint/blob/main/docs/checks.md)
was 1.7.12. [Squawk](https://squawkhq.com/docs/) was 2.75.0.
No equivalent surfaced for the remaining configurable workflow policies,
foreign key indexing or delete actions. Squawk's integer width preferences
also leave the choice of allowed key types to the repository.

There is no `dockerfile-*` family here. Keep `docker-build-secrets` (6/0).
The [Hadolint catalog](https://github.com/hadolint/hadolint#rules) has no
configured secret-name counterpart to shortlist. Our check also follows
workflow build arguments and shell commands outside the Dockerfile.
This was a catalog comparison only. Knip's unused-code analysis has no named
candidate in these families. The jscpd integration is intentional
([#4800](https://github.com/jongleberry/no-mistakes/issues/4800)).
