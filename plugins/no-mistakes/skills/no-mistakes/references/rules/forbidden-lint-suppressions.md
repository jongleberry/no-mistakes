# `forbidden-lint-suppressions`

Reject selected lint-suppression directives that disable protected rule IDs.

```yaml
rules:
  - rule: forbidden-lint-suppressions
    scope: repository
    options:
      files: ["src/**/*.{js,jsx,ts,tsx}"]
      ruleIds: [react/purity]
      rulePrefixes: [react-hooks-js/]
      banBlanketDisable: true
      message: "Fix the component's purity or refs violation instead of disabling its rule."
```

To protect Python and Go checks, set `files: ["**/*.py", "**/*.pyi", "**/*.go"]`
and `ruleIds: [F401, arg-type, errcheck, SA1000]`. Set `banBlanketDisable: true`
to catch directives without codes. Remove the suppression and fix the unused
import, argument type or unchecked error.

Use rule-level `include` for skipped directories, for example
`include: ['tools/build/**', 'spec/fixtures/**']`. Keep `options.files`
narrow, such as `['**/*.test.mts']`. Rule-level `exclude` still wins.

A leading `// @ts-nocheck` can hide errors throughout a file. A later comment
with that text cannot disable file checking. A Biome comment such as
`// biome-ignore lint/suspicious/noVar: migration` can hide a lint violation.
The same selection covers file-wide `biome-ignore-all` comments and both
ends of a `biome-ignore-start` and `biome-ignore-end` range.
Quoted examples and ordinary prose do not count.

## Why and when

Use this repository check when a centrally enforced lint rule must remain active
in selected source files. It also checks oxlint directives when ESLint does not
own those files. Keeping the policy in one configured application avoids
separate scripts that mistake strings or examples for actual comments.

## What it catches

The check reads real comments from the shared TS/JS AST fact pass, C# `#pragma
warning disable` directives and `[SuppressMessage]` attributes from tree-sitter
C# ASTs, and Swift `swiftlint:disable*` comments from tree-sitter Swift ASTs.
Rust inline allowances are checked by [`rust-no-inline-allows`](rust-no-inline-allows.md).

For TS/JS it recognizes line and block comments, comma-separated rule lists, and
the same-line and next-line variants. Quoted rule IDs are matched without their
surrounding quotes. Strings, template text, regex literals, JSX text, and JSX
attribute values are not comment directives.

For C# it checks `#pragma warning disable` (stripping trailing comments, ignoring
`#pragma warning restore`) and `[SuppressMessage]` attributes resolved to
`System.Diagnostics.CodeAnalysis.SuppressMessage` by qualification or a using
in the same file. A bare name alone can refer to a custom attribute. When
attribute checks are enabled, a global alias for the framework attribute
in a selected file reports `incomplete` at its declaration because other
files can use it. The rule extracts the ID before `:` from positional or
named `checkId:` string literals. Empty or dynamic IDs report `incomplete`
only for attribute checks. Syntax errors always report `incomplete`.

For Swift it checks `swiftlint:disable`, `swiftlint:disable:this`,
`swiftlint:disable:next`, and `swiftlint:disable:previous` in line and block
comments (ignoring `swiftlint:enable`, prose, strings, and unknown suffixes).
Syntax errors fail closed in `incomplete`.

For Python, Ruff identifies comment tokens in `.py` and `.pyi` files.
`# noqa: F401` protects an import from the unused-import check. A file-wide
`# ruff: noqa` disables every Ruff rule. A bare `# noqa` or `# type: ignore`
also counts as a blanket disable. `# type: ignore[arg-type]` targets only
`arg-type`. A string containing `"# noqa: F401"` leaves the check active.

The `ruff: noqa` option also selects `# flake8: noqa` on its own line.
Both spellings accept a list of rule IDs to limit the file-wide exemption.

For Go, tree-sitter identifies line comments such as `//nolint:errcheck`.
The check accepts spaces after the slashes, lowercases linter names and
skips empty entries in a list. The blanket ban includes `//nolint` and
`//nolint:all`. Quoted strings and block comments do not count.

The `lint:ignore` option covers both `//lint:ignore SA1000 migration`
and the file-wide `//lint:file-ignore SA1000 migration`. Staticcheck
matches each comma-separated pattern against check names. Empty entries
are ignored. With `SA1000` protected, `SA*` reports `SA1000`. A glob that
overlaps a protected prefix reports the pattern itself. A bare `*` counts
as a blanket disable.

Each finding reports the source file, the directive's line, and one forbidden
rule ID in `target`. A directive that names multiple forbidden IDs produces one
finding per offending ID. A trailing `--` reason does not become a rule ID.

`ruleIds` matches exact strings: `react/purity` does not also select
`react/purity-extra`. `rulePrefixes` matches literal prefixes; configure
`react-hooks-js/` to select that namespace, including its slash. No namespace
separator or wildcard is added automatically.

`files` is required and must contain at least one repository-relative glob. It narrows the rule
application's existing project/include/exclude scope; it never selects a file
outside that scope. Unsupported file extensions are excluded. There is no
implicit whole-repository file selection.

## Options and defaults

| Option              | Meaning and default                                                                                          |
| ------------------- | ------------------------------------------------------------------------------------------------------------ |
| `files`             | Required nonempty list of repository-relative source-file globs.                                             |
| `ruleIds`           | Exact forbidden lint rule IDs; default `[]`.                                                                 |
| `rulePrefixes`      | Literal forbidden lint rule ID prefixes; default `[]`.                                                       |
| `directives`        | Selected directive names; defaults to the lint forms below.                                                  |
| `banBlanketDisable` | Reject selected directives with no IDs, `swiftlint:disable all`, `//nolint:all` and a bare `*` in `//lint:ignore` or `//lint:file-ignore`. Defaults to `false`. |
| `message`           | Optional custom explanation; by default the diagnostic names the forbidden suppression and how to remove it. |

The default directive names are `eslint-disable`, `eslint-disable-line`,
`eslint-disable-next-line`, `oxlint-disable`, `oxlint-disable-line`,
`oxlint-disable-next-line`, `#pragma warning disable`, `SuppressMessage`,
`swiftlint:disable`, `swiftlint:disable:this`, `swiftlint:disable:next`,
`swiftlint:disable:previous`, `noqa`, `ruff: noqa`, `type: ignore`, `nolint`, and
`lint:ignore`. A configured `directives` list replaces that default; `[]` selects no directives.
An unrelated allowed rule ID does not produce a finding. An empty lint rule
list (such as `/* eslint-disable */`, `#pragma warning disable`, or
`// swiftlint:disable`), or `swiftlint:disable all` or `//nolint:all` when `"all"` is not matched
by `ruleIds`/`rulePrefixes`, produces a finding with target `*` only when
`banBlanketDisable` is enabled.
That option does not widen `files` or enable this check by itself.

Select `biome-ignore` in `directives` and match full categories such as
`lint/suspicious/noVar` with `ruleIds` or `lint/` with `rulePrefixes`.
A protected `lint/suspicious/noVar` ID also matches `lint/suspicious` and
`lint` suppressions. The same parent categories cover a
`rulePrefixes` entry such as `lint/suspicious/no`. Only complete parent
segments match. Set `banBlanketDisable` to reject bare `lint` even without
protected rules.
Select `@ts-nocheck` for leading single-line file directives.
TypeScript's `@ts-ignore` and `@ts-expect-error` are opt-in. For example, this
selection checks those two directives instead of the default lint directives:

```yaml
# Partial: under the rule's `options`
directives: ["@ts-ignore", "@ts-expect-error"]
```

Each selected TypeScript directive is reported with its directive name as the
finding target. Lint `ruleIds` and `rulePrefixes` do not narrow that selection.

For block comments, TypeScript directives must be on the final content line
before `*/`. A leading JSDoc star is supported:

```ts
/**
 * @ts-ignore */
```

Putting the closing `*/` on a separate following line does not create a
TypeScript directive. Triple-slash forms are supported; adding a fourth slash
does not create one. The finding still points to the directive's line.

## Valid example

With `react/purity` protected, this unrelated suppression remains allowed:

```ts
// eslint-disable-next-line no-console -- logging is intentional
console.log("starting");
const example = "eslint-disable react/purity";
```

## Counterexample

```ts
/* eslint-disable react/purity, react-hooks-js/refs -- temporary workaround */
```

Both configured IDs are reported. A file outside `files` is not checked, even
when it contains the same comment.

## Fix

Remove the forbidden ID from the directive and fix the underlying lint
violation. If the code is intentionally outside this policy, narrow the
configured file scope. Blanket disables can be rewritten to list only allowed
rule IDs. Removing a TypeScript suppression requires fixing the type error or
adjusting the explicit TypeScript directive selection.

There is no automatic fix: deleting a suppression without fixing its cause can
expose an existing lint or type error.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Suppression

The standard no-mistakes directives apply to this check, including file,
same-line, and next-line suppression. For a reviewed exception:

```ts
// no-mistakes-disable-next-line forbidden-lint-suppressions -- reviewed exception
// eslint-disable-next-line react/purity
```

Use `no-mistakes-disable-file forbidden-lint-suppressions` for a whole-file
exception or `no-mistakes-disable-line forbidden-lint-suppressions` on the
reported line. These are independent of the lint directives being checked.

## Related rules

- [`forbidden-calls`](forbidden-calls.md) restricts calls through configured roots.
- [`require-storybook-stories`](require-storybook-stories.md) requires coverage
  for selected UI components.

## CLI and Node API

Run `no-mistakes check --root . --format json`, or await `check({ root, config })`
from `no-mistakes`. The check uses the existing asynchronous `checkJson` binding
and appears in the ordinary `rules` report. Batched `analyzeProject()` check
reports use the same configured behavior. Import the exported
`ForbiddenLintSuppressionsOptions` and `ForbiddenLintSuppressionDirective` types
when constructing configuration for downstream tools.
