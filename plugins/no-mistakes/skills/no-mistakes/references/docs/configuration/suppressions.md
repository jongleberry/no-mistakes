# Suppression hygiene

`check` reports `no-mistakes-disable-line`,
`no-mistakes-disable-next-line`, and `no-mistakes-disable-file` comments that
suppressed no finding during the run. This catches stale exceptions when code
or a finding's location changes. Each diagnostic names the rule and points to
the comment's file and line.

```yaml
# Repository setting; not a rule's options.
reportUnusedDisableDirectives: advise
```

| Value | Behavior |
| --- | --- |
| `advise` (default) | Return non-failing diagnostics in `advisories`. |
| `report` | Return diagnostics in `rules`; CLI `check` exits nonzero. |
| `ignore` | Report unknown rule IDs in `advisories` and omit other hygiene diagnostics. |

`unused-disable-directive` means the named check rule is enabled but the
comment hid nothing. A quiet audit alone does not prove the comment was
needed. If the rule could not finish analyzing a file, the audit defers
judgment for that rule and file. A `no-mistakes-disable-file` directive can
hide some `incomplete` diagnostics without making the analysis complete. When
suppression accounting is visible, such a hidden entry uses domain `incomplete`.
If a diagnostic appears, repair the reported input and rerun before removing
the directive. If the rule cannot identify which files the failure affects,
the audit defers judgment for the entire rule invocation.

`invalid-disable-directive` separately
identifies an unknown rule name, a known rule that is disabled, or an
ineffective comment placement. Use the canonical rule ID,
which is the configured `rule` value. The structured finding's `target` contains
the ID and its `rule` identifies the hygiene diagnostic.

For example, with `postgres-explicit-columns` enabled for this SQL file:

```sql
-- no-mistakes-disable-next-line postgres-explicit-columns: legacy projection
SELECT * FROM users;
-- no-mistakes-disable-next-line postgres-explicit-columns: stale exception
SELECT id FROM users;
```

The first comment is used. The second produces `unused-disable-directive` at
the comment line. Remove it. If a justified exception stopped matching after
a finding moved, place it at the reported statement instead and rerun the
check. Fix a misspelled rule ID or remove a comment for a disabled rule.

The audit scans the union of declared rule applications' project or repository
roots, narrowed by their top-level `include` and `exclude`. It includes disabled
applications so their stale exceptions remain visible. Rule-specific input
options are not reinterpreted as audit file filters, with one containment
exception: when [`github-actions-runner-policy`](../../rules/github-actions-runner-policy.md)
selects a workflow symlink that resolves outside the checkout (a selection
narrowed by runner policy's `excludePaths` option, so symlinks matched by
`excludePaths` remain eligible for the directive audit), both shared suppression
lookup and the directive audit skip that external target. This means a directive in
a file skipped by a rule's own `exclude` option (or an option such as
`sqlInclude`) can still be reported as unused: the audit selects files from the
declared roots and top-level filters, not from that rule's input options. A
known rule outside its enabled application scope is reported as disabled or out
of scope. With no rule applications, unknown IDs are still checked in
the configured project scopes. If there are no projects, the check uses
the existing repository source inventory.

[Check selectors](../cli/check.md#selecting-rules-with---only-and---skip)
defer unused-directive findings during a partial run if a selector excludes
any application of the rule that could cover the directive's file. The
excluded application's findings are unknowable. An ineffective Rust
documentation comment still gets an invalid-placement finding when a
retained application of the rule covers the file. An `--only` run also
exempts directives for omitted queue and integration
checks. Unknown directive IDs still get reported in declared rule scopes
within the check’s file inventory. This includes files that a skipped
application explicitly includes under a directory excluded by
`filesystem.skipDirectories`. Those extra files are scanned for unknown IDs
only.

An unreadable file in the audit scope is not silently skipped: it produces an
`unused-disable-directive` read-failure diagnostic at line 1 with
`target: "unanalyzable"`, routed through `reportUnusedDisableDirectives`
(`advisories` under `advise`, `rules` under `report`, omitted without reading
under `ignore`). Files with invalid UTF-8 continue to be decoded lossily from
retained bytes so directives in them are still audited. By exception, a
workflow symlink selected by `github-actions-runner-policy` that resolves
outside the checkout is skipped without reading and produces no
`unused-disable-directive` diagnostic, even under
`reportUnusedDisableDirectives: report` or runner policy `unanalyzable: ignore`
(broken or missing guarded symlinks still emit the read-failure diagnostic
during hygiene audits).

### Executed SQL templates

A trailing SQL `-- no-mistakes-disable-line <rule>` works in a standalone
`.sql` file but is ignored inside an executed query. Use the line the finding
reports to choose where to put the comment.

Put the directive on its own line directly above the reported line. If the
new line is in host code, use `#` in Python and `//` in JavaScript, TypeScript,
Rust, C# and Swift. When a quoted argument starts on its own line, put the
comment above the opening quote.

```python
cursor.execute(
    # no-mistakes-disable-next-line postgres-no-offset
    "SELECT id FROM orders OFFSET 1"
)
```

```ts
// no-mistakes-disable-next-line postgres-no-offset
query(`SELECT id FROM orders OFFSET 1`);
```

Use `--` only if the new line falls inside the SQL string. Here the opening
backtick comes before the new line, so the directive is part of the SQL.

```ts
query(`SELECT id FROM orders
-- no-mistakes-disable-next-line postgres-no-offset
OFFSET 1`);
```

The unused-directive audit checks next-line comments in recovered executor
SQL at their physical source locations. It skips trailing SQL comments and
unexecuted strings.

### Naming rules

Each directive names one rule ID. Put separate directives on separate lines
when a file needs exceptions for multiple rules:

```ts
// no-mistakes-disable-file rule-a: legacy exception
// no-mistakes-disable-file rule-b: same legacy exception
doSomething();
```

Comma-separated rule IDs are not supported. For example,
`no-mistakes-disable-next-line rule-a, rule-b` does not match `rule-a`: the
comma is not a valid separator between the rule ID and an optional reason.
`rule-b` is not matched either. The `no-mistakes-disable-file` and
`no-mistakes-disable-line` forms follow the same one-rule grammar. The audit
reports both names with `invalid-disable-directive`. Only ESLint reads lists; see
[the names that ESLint owns](#names-that-eslint-owns).

The result describes this invocation. It does not establish whether an
exception would be needed under a different configuration.

### Where a directive works

| Directive | Place it |
| --- | --- |
| `no-mistakes-disable-file` | In a line comment before the first statement. A shebang, a licence comment, a leading `---`, and Markdown front matter may come first. `"use client"`, a Python docstring, and SQL such as `BEGIN;` are statements, so put the comment above them. |
| `no-mistakes-disable-next-line` | On its own line, directly above the finding, with no code before or after it. |
| `no-mistakes-disable-line` | In a comment at the end of the line with the finding. |

JavaScript and TypeScript also accept `disable-line` and `disable-next-line` in
a one-line block comment. JSX children have no other comment form:

```tsx
{/* no-mistakes-disable-next-line playwright-unique-html-ids: only one is shown */}
<b id="name" />
```

`invalid-disable-directive` reports a comment that cannot suppress anything
where it stands: a file directive after the first statement, a next-line
directive that shares its line with code (also code after a block comment, as in
`/* no-mistakes-disable-next-line rule */ run();`), a directive in a block comment that
the language does not accept, and `--no-mistakes-disable-...` in SQL without a
space after `--`. The message says where to move it. A directive inside a
longer block comment is treated as documentation and is not reported.

Comments are read with the grammar of the file's language, so an apostrophe in
JSX text, a Rust lifetime, or a workflow name does not hide a later directive,
and directive text inside a string is not a directive. This covers JavaScript,
TypeScript, Rust, Python, Ruby, Bash, C#, Swift, SQL, YAML, TOML, and Markdown.
Other file types, and files that do not parse, are read line by line. There, an
unpaired quote on an earlier line can hide a same-line directive; use the
next-line form. MDX suppression is also read line by line.

Markdown and MDX code fences, indented code, and inline code are examples rather
than live comments. Only HTML comments outside those code regions participate
in their audit. Rust strings and raw strings likewise do not create audit
directives.

In Rust, only [`duplication`](../../rules/duplication.md) reads ordinary block
comments (`/* ... */`). A one-line block comment that names any other rule
suppresses nothing and is reported as `invalid-disable-directive`; write it as a
`//` comment. A longer block is documentation and is not reported, except that an
unknown rule ID in it is reported as a likely typo. A next-line block comment for
`duplication` also works when code follows it on the same line.

Rust documentation comments (`///`, `//!`, `/** ... */`, and `/*! ... */`)
are documentation, not suppression comments. A directive written in one is
reported as `invalid-disable-directive` because its placement is ineffective,
even when the named rule ID is valid and enabled. The finding's `target` is the
named rule ID and its `rule` is `invalid-disable-directive`. Move a real
exception to a plain `//` comment at the code location where it should apply:

This applies to both line and block documentation forms, whether they document
an item (`///`, `/** ... */`) or a module (`//!`, `/*! ... */`). For example,
each directive below is documentation and cannot suppress the rule:

```rust
//! no-mistakes-disable-next-line some-rule: module docs, ineffective
/*! no-mistakes-disable-next-line some-rule: module docs, ineffective */

/// no-mistakes-disable-next-line some-rule: documentation, ineffective
fn line_docs() {}
```

```rust
/// no-mistakes-disable-next-line some-rule: this does not suppress the check
fn example() {}

// no-mistakes-disable-next-line some-rule: justified exception
fn legacy_example() {}
```

Block documentation comments follow the same rule: a directive outside a fenced
example is invalid. An ordinary one-line block comment is invalid too, unless it
names `duplication`:

```rust
/** no-mistakes-disable-next-line some-rule: ineffective documentation directive */
fn documented_api() {}

/* no-mistakes-disable-next-line some-rule: ineffective, use a plain // comment */
fn ordinary_comment() {}
```

Fenced examples inside Rust documentation comments remain documentation and
are ignored by the audit. This lets docs show directive syntax without creating
an ineffective-directive finding:

````rust
/**
 * Example syntax:
 * ```rust
 * // no-mistakes-disable-next-line some-rule: example only
 * fn example() {}
 * ```
 */
fn documented_block_api() {}
````

Exclude test data with the rule application's top-level `exclude`, for example
`exclude: ["fixtures/**", "test-cases/**"]`. Apply those exclusions to every
rule application whose declared scope includes the test data: the audit uses
the union of their scopes. Rule-specific input options do not exclude files
from that union, aside from the `github-actions-runner-policy` outside-checkout
workflow symlink containment exception described above.

These diagnostics are added after suppression filtering; another disable
comment cannot hide them. Configure `ignore` to omit hygiene diagnostics other
than unknown rule IDs, which remain advisory.

The audit reuses the request's source store and retains comment metadata before
analysis. Suppression filtering builds a request-scoped disable-comment index
per source file, then looks up findings in that index instead of scanning
the file's comments for every finding. Checks that otherwise need only paths
can therefore read additional selected source text. Under `ignore`, the audit
still checks for unknown rule IDs and skips unused, disabled, and ineffective
placement diagnostics; suppression filtering for enabled checks retains its
existing behavior.

Registering `test-no-duplicate-bodies` can make an existing unknown-rule entry
stale even in `ignore` mode and with the rule disabled. The stale entry fails
the check. After upgrading, review the stale entries and run
`no-mistakes check --write-baseline` to prune them.

The newer suppression audit recognizes JavaScript directives on lines separated
by bare CR and Unicode line separators. Upgrade every job that reads a shared
baseline before committing entries for these directives. If you roll back the
CLI, restore the baseline from before the upgrade so the older CLI can still
check it.

CLI `check`, async `check()`, and `analyzeProject()` reports with
`type: "check"` use the same repository setting and diagnostic channels.
`includeSuppressed` remains an independent, opt-in ledger of findings actually
hidden by directives; it is not required to report unused comments. A React
component can have one public ledger row while several fetch directives count
as used, including when an unsuppressed fetch keeps the component's violation
visible. An entry-file directive on a Next.js config also counts when it hides
a finding attributed to a delegated helper.

### Names that ESLint owns

This audit covers no-mistakes check rules. `eslint-plugin-no-mistakes` uses the
same comment keywords for its own rules, so the rule name decides who owns a
comment:

| Name in the comment | Owner |
| --- | --- |
| A check rule, such as `complexity` | This audit, even if the plugin has a rule with the same name. |
| A rule that only the plugin has, such as `vitest-timeout-cap` | ESLint. This audit does not report it. |
| A prefixed plugin name such as `no-mistakes/vitest-timeout-cap`, including names from newer plugins | ESLint. The audit also leaves well-formed misspellings in this namespace alone. Verify the name in the installed plugin. |
| Anything else, such as a misspelled bare name or `no-mistakes/complexity` | Reported as `invalid-disable-directive`. |

ESLint also accepts a comma-separated list and ignores the names that it does not
know. The audit therefore checks each name after the first and reports, with
`invalid-disable-directive`:

- a bare name that neither tool has, such as a misspelled one;
- a name that only `check` has, because `check` does not read lists. Give that
  rule its own comment.

```ts
// Reported: the second name is misspelled, so ESLint ignores it.
// no-mistakes-disable-next-line vitest-timeout-cap, test-no-unfailable-asertion -- reviewed
// Correct:
// no-mistakes-disable-next-line vitest-timeout-cap, test-no-unfailable-assertion -- reviewed
```

Write the reason after `--`. The list also ends at a `:` and at an entry of more
than one word, because the audit takes that for a reason. Names separated only by
spaces are not checked for the same reason, so use commas.

ESLint reports its own unused comments through its
`reportUnusedDisableDirectives` setting.

## Allow-entry hygiene

Configured exception lists share invocation-local usage accounting. An entry
counts as used when its selector matches a finding before allow filtering.
All overlapping entries matching that finding count as used; one entry does
not become stale merely because an earlier entry also matches it.

PostgreSQL catalog `allow` entries (`table:`, `column:`, `index:`, `trigger:`,
`constraint:` objects) match by normalized table identity, the same quoted and
unquoted normalization the catalog reader uses for table keys. `table:"users"`
and `table:users` select the same table, are not reported stale when the other
spelling is the one the finding uses, and are rejected as duplicates of each
other. A mixed-case table matches only its quoted spelling (`table:"Users"`).
Column, index, trigger, and constraint names are exact.

Stale diagnostics use `rule: "unused-allow-entry"`, with the
configuration file and entry line in `file` and `line`, the checked rule ID in
`import`, and the selector in `target`. Entry lines refer to the authored
sequence item under that rule option, even when an earlier rule has already
been checked or contains the same string. Their message names the rule and option.
The [`test-correspondence`](../../rules/test-correspondence.md#baseline)
`baselineFile` rows use the same diagnostic: `file` and `line` locate the row in
the baseline JSON, `import` is `test-correspondence`, and `target` is the row's
finding file. Remove an obsolete entry, or correct its selector if the
exception is still needed. Reporting unused exceptions prevents obsolete intent from silently
hiding future violations.

Set the repository policy independently of disable-comment hygiene, or override
it on an individual rule application:

```yaml
reportUnusedAllowEntries: advise
rules:
  - rule: file-extension-policy
    scope: repository
    reportUnusedAllowEntries: report
```

| Value | Behavior |
| --- | --- |
| `advise` (default) | Return `unused-allow-entry` diagnostics as non-failing `advisories`. |
| `report` | Return them in `rules`; CLI `check` exits nonzero. |
| `ignore` | Omit `unused-allow-entry` diagnostics. |

When omitted on a rule application, `reportUnusedAllowEntries` inherits the
repository setting (default `advise`). Multiple applications of the same rule
route their `unused-allow-entry` diagnostics independently according to each
application's effective policy, except when `test-correspondence` applications
share one `baselineFile` (which uses the strictest policy among the
applications referencing it; see
[`test-correspondence`](../../rules/test-correspondence.md#baseline)). Changing the policy retains the same diagnostic
message, file, line, rule, import, and target. `reportUnusedDisableDirectives`
configures comments only. Disable comments and a rule application's advisory
severity cannot demote or suppress these hygiene diagnostics. CLI `check`, async
`check()`, and `analyzeProject()` check reports use the same policy and report
shape. Established rule-specific stale findings described below keep their
existing contracts; this setting controls only `unused-allow-entry` diagnostics.

An entry is stale only when the run checked its entire relevant selector
scope and none of those checks produced a matching finding. For a file glob,
every matching file in the request's visible inventory must have been checked
successfully by that rule application. A partially checked glob stays silent,
even when no finding matched the checked subset. Excluded files, changed-file
restrictions, disabled applications, read/parse failures, and
uncertain coverage cannot establish staleness. An empty match set is not proof
of a checked scope. Graph-dependent checks also require usable supporting facts.
The audit never widens a run or parses files again to establish coverage.
A literal file selector within the application's configured scope is also proven
stale when its path is absent from both the request's visible inventory and disk.
Remove the entry or correct its path. Existing excluded or ignored files stay
silent. Globs matching nothing do not prove staleness, and narrowed runs do not
audit paths outside their selected scope. This applies to file selectors in all
finding exception lists, including reasoned paths, workflow job selectors, and
Storybook component keys and `tsconfig-gate-coverage.allowProjects`. Rule-specific
include/exclude patterns and configured location scopes also bound this proof.
Explicit partial work lists stay silent for missing paths even when they borrow
a complete shared inventory. No additional discovery or parsing is performed.
Regex and package-name entries have no file selector, so the audit requires
complete coverage of their visible file domain; otherwise it stays silent.

For example, `allow: ["src/**"]` cannot be reported stale when the run checked
only `src/one.ts` and left `src/two.ts` outside scope. It can be reported when
all matching relevant files were checked and none needed the exception.

New advisory reporting covers `query-reached-per-item`, `no-raw-ephemeral-port`,
`swift-no-raw-print`, `swift-viewmodel-main-actor`,
`csharp-no-async-void-delegate`, `file-extension-policy`, `lockfile-allowlist`,
`package-json-workspace-coverage`, `workspace-package-cycles`,
`postgres-json-relation-ids`, nested `forbidden-dependencies` allowed files,
`no-test-git-sha` allowed contexts, `test-email-domain-policy` allowed email
patterns, `package-json-required-fields` unscoped-name exceptions, and
`no-git-identity-mutation` conditional workflow allowances. Schema-backed
JSON-relation allowances require complete applicable catalog coverage;
combined catalog/write checks remain silent when coverage is uncertain.

For `query-reached-per-item`, prefer an allowance such as
`{file: src/tasks.ts, function: backfillPage, callee: query}`.
The optional `function` selects the exact enclosing caller name shown in the
finding's call path; `callee` and one-based `line` further narrow it. All supplied
selectors must match the same finding. A finding in another function cannot
mark that entry used. Existing file-only allowances still suppress the whole
file and are still reported when unused under `reportUnusedAllowEntries`.

Existing PostgreSQL catalog, SQL, workflow-timeout, Storybook, tsconfig, and
Markdown-eval allow lists keep reporting under the ID and severity of their own
rule, not as `unused-allow-entry`. Where such a rule reports a stale PostgreSQL,
workflow-timeout, Storybook, or `tsconfig-file-coverage` entry, the finding is on
the line of that entry in the config file, and the message says to remove it.
Existence-based checks still apply where a rule has them. These rules no longer
call an entry stale solely because its files were outside the checked scope.
Existing in-scope stale findings can therefore still fail `check`; the new
advisory diagnostic does not demote them or duplicate their reports.

Policy vocabularies such as allowed SQL types, accepted YAML keys, and permitted
manifest fields define valid input rather than individual finding exceptions.
They are not audited as suppressions. File and root exclusions continue to
control analysis scope rather than becoming allow entries.

### Coverage boundaries

The lists above describe implemented hygiene coverage, not every option whose
name contains `allow`, `ignore`, or `exempt`. These additional exception selectors
use the same finding-based accounting:

| Rule | Option | Complete-scope requirement |
| --- | --- | --- |
| `no-empty-or-comments-only-files` | `intentionallyEmpty` | The exact selected file was read successfully with a supported extension. Only empty or comment-only content uses the exception; existing excluded, unreadable, or unsupported files cannot prove staleness; absent literal paths use the missing-file proof above. |
| `postgres-required-comments` | `exemptColumnNamePatterns` | Column checks are enabled and the applicable catalog is complete. Only otherwise reportable missing or short comments use each overlapping pattern. |
| `postgres-column-naming` | `ignoreTablePatterns` | The applicable catalog is complete. Only otherwise reportable column-policy findings use each overlapping table pattern. |
| `postgres-finite-text-columns` | `ignoreTablePatterns` | The applicable catalog is complete. Only otherwise reportable finite-text findings use each overlapping table pattern. |
| `postgres-object-naming` | `plural.ignorePatterns` | Plural checks are enabled and the applicable catalog is complete. Only otherwise reportable pluralization findings use each overlapping pattern. |
| `postgres-sql-shape-policy` | `shapeOptions.keysetOnlySweep.ignoreTables` | The configured SQL and embedded-executor domain is fully checked. Only otherwise reportable full-table sweeps use matching selectors; partial, failed, or unrecoverable analysis cannot prove staleness. |
| `dependabot-cooldown-policy` | `exemptEcosystems` | Every in-scope Dependabot config was checked successfully. |
| `duplication` | `exceptions`, `baselineFile` | The clone scope was fully checked, including every member of the clone group or both sides of a pair, or any member file was deleted. The scope of `baselineFile` is the application's `include`. For `exceptions`, files outside `include` count as unchecked. |
| `coverage-patch` | `exceptions`, `baselineFile` | The entry's file was deleted. For `exceptions`, complete LCOV evidence for a changed file is enough too. |
| `no-cross-package-relative-imports` | `allow` | Candidate importers for the package pair were checked successfully. |
| `postgres-held-client-imported-calls` | `allowModules` | The scope has a TypeScript or JavaScript file, and every file in it was read, also those in other languages. |
| `postgres-materialized-view-shape` | `allowBaseTables`, `allow` | The catalog and view-analysis evidence are complete. |
| `test-fixture-size-cap` | `exemptions` | All matching fixture files were analyzed successfully. |

For example, a table ignore pattern matching only compliant columns is stale;
matching a table name alone does not use the exception. Every overlapping
entry that would suppress a finding counts as used. The hygiene setting does
not widen the analysis scope or add another source/parse pass.

Several other exception lists already have their own stale diagnostics:
`postgres-no-add-column.allowedMigrations`,
`postgres-fk-index.allowedColumns` and `allowedTables`,
`postgres-redundant-index.allowedIndexes`,
`postgres-required-predicates.partitionKeyExemptions`, and
`postgres-column-naming.foreignKeys.requireForeignKey.exempt`. These retain
their rule IDs, messages, locations, severity, and existing matching semantics;
they do not also emit `unused-allow-entry` for checked files. Missing literal
`allowedMigrations.path` selectors use the shared hygiene policy. Workflow topology's
`unlockedWorkflowReasons` likewise has its own stale-reason check.

Policy vocabularies are deliberately outside this audit. This includes
`strict-package-layout.allowedRootFiles` and `allowedSubdirs`,
`production-dependency-declarations.allowedFields`,
`github-actions-composite-step-schema.allowedKeys`, PostgreSQL accepted column
or array element types, `postgres-explicit-columns.allowWholeRowFunctions`,
`postgres-object-naming.doubleUnderscore.allowPattern`,
`postgres-sql-shape-policy.shapeOptions.literalLimit.allowedValues`, and
`workflow-topology-policy.secretInventory.builtInExemptions`. They define
valid layouts, fields, types, function forms, values, or platform-provided
secret names, rather than individual finding exceptions. Secret inventory's
`reportUnused` audits declared repository and environment secrets under its
own contract; it does not audit built-in exemptions. Boolean policy switches,
root/file exclusions, and include filters also remain outside allow-entry
accounting.

`postgres-grouping-not-aggregation` supports the standard file, line, and next-line
directives in raw SQL and embedded source. Its five shape codes appear in advisory
`target` fields for consumer filtering, not as additional disable-comment rule IDs.
Retain a grouping optimization with a location-scoped directive and measured
explain-analyze and benchmark evidence; see the [rule examples](../../rules/postgres-grouping-not-aggregation.md).

## PostgreSQL migration statements

Use `postgres-unparseable-sql` as the directive name to suppress parser
diagnostics across all selected schema and statement rules for a reviewed migration line.

```sql
-- no-mistakes-disable-next-line postgres-unparseable-sql: publication reviewed separately
CREATE PUBLICATION app_changes FOR TABLE accounts;
```

The directive also accepts the line and file forms. It leaves other findings
visible, even on the same line. A rule-specific directive takes precedence.
In `.sql` files the shared directive also covers statement parser failures
when no schema rule is enabled or a rule-specific directive already
suppressed the schema diagnostic. This includes parser
advisories from `unanalyzable: advise`. Other advisories stay visible.
With `--include-suppressed`, a shared directive produces one entry per
suppressed result with `rule` set to `postgres-unparseable-sql`. The reason
identifies the affected rule. This name is only for directives.

Grouped advisories retain application names and numbers. If a selected rule
could not finish analyzing the file, the audit cannot establish that the
shared directive was unused and skips that finding.
The audit also defers that decision when `--only` or `--skip` leaves out a
rule that could use the directive, even if another SQL rule still runs.

When `baselineRatchet` is enabled, the ratchet counts unreadable SQL as
`unanalyzable` sites before rule suppression. Neither a shared directive nor
a rule-specific directive exempts those sites. See the
[baseline exemption rules](baseline-ratchet.md).
