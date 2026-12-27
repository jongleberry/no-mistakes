<!-- cspell:ignore noqa nolint errcheck Staticcheck -->

# `forbidden-lint-suppressions`

Reject selected lint-suppression directives that disable protected rule IDs.

A leading `// @ts-nocheck` can hide errors throughout a file. A later comment
with that text cannot disable file checking. A Biome comment such as
`// biome-ignore lint/suspicious/noVar: migration` can hide a lint violation.
Protecting that rule also catches suppressions of `lint/suspicious` and
`lint`, while `lint/style` leaves it active.
Parent categories also suppress protected rule prefixes. A bare `lint`
suppression disables all lint rules and counts as a blanket disable.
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
Swift syntax errors fail closed in `incomplete`.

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

An explicit include can select tests under normally skipped directories such
as `build` and `fixtures`. That lets a team protect its own build scripts
without adding unrelated generated files to dependency analysis. Exclusions
and the configured file patterns still apply.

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

## Related rules

- [`forbidden-calls`](forbidden-calls.md) restricts calls through configured roots.
- [`require-storybook-stories`](require-storybook-stories.md) requires coverage
  for selected UI components.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/forbidden-lint-suppressions.md).
