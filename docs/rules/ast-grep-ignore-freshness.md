# `ast-grep-ignore-freshness`

## Why and when

Ast-grep `ignores` entries are path globs. A literal that names no tracked file,
or a glob that matches no tracked path, is stale configuration. The check is
opt-in and compares each entry with the tracked file inventory. It does not
parse source text, and a finite string-set comparison cannot decide whether a
wildcard matches some inventory path.

## What it catches

Each string ignore, and each `{glob, caseInsensitive}` object, must match at
least one tracked path. A glob matches with ast-grep's glob rules: `*` can
cross `/`, and a dotfile path matches. `!` is a literal character, not a
negated glob. Ast-grep strips a leading `./` from the file path and matches
the ignore text as written, so `./src/items.ts` does not match `src/items.ts`.

Paths are relative to the directory of the `sgconfig` file that discovered the
rule. A root `sgconfig.yml` uses repository paths. With
`files: [packages/widgets/sgconfig.yml]`, `src/items.ts` matches
`packages/widgets/src/items.ts` and not a repository-root `src/items.ts`. A
rule file named directly in `files`, with no `sgconfig`, stays relative to the
repository root. When `files` also lists the `sgconfig` that owns that rule
directory, the `sgconfig` directory still wins.

A rule file may contain several YAML documents separated by `---`. Each
document's ignores are checked. A document that is not valid YAML is a
finding. A YAML merge that cannot be applied points to its original `<<`
key in the affected document. Documents parsed before that error are still
checked. A flow list
such as `ignores: ['src/missing.ts', 'src/items.ts']` reports the line that
contains the entry, including when the list continues on later lines. A
comment after `ignores:` does not move the entry, and a `-` item at the same
indent as `ignores:` is that entry. The same text on a
`pattern:` line is not an ignore entry and does not move that line.

An entry that matches only an untracked file or only a gitignored file is
still reported. Inside a Git worktree the inventory is the tracked set,
including tracked files under source skip directories such as `fixtures/`.
Outside Git, the rule uses the ignore-aware visible inventory.

`files` names the configs to read. Each entry is a tracked rule YAML file, a
directory of tracked rule YAML, or a tracked `sgconfig` file whose `ruleDirs`
are scanned. When `files` is empty, the rule reads root `sgconfig.yml` or
`sgconfig.yaml` and the tracked YAML under its `ruleDirs`.

Selected YAML source and structured documents are loaded once per request
and shared across rule applications. This retains the existing parser,
including merge keys and partial-document errors; selection, strict UTF-8
read errors, and freshness findings keep the same semantics.

The examples also enable the optional inline source-comment scan described in
the [reference options](../../plugins/no-mistakes/skills/no-mistakes/references/rules/ast-grep-ignore-freshness.md#options-and-defaults).
With `sourceInclude` configured, the rule reports inline `ast-grep-ignore:`
directives whose rule IDs are unknown or empty. That scan is separate from
the glob freshness check, which does not parse source text.

## Valid example

`src/items.ts` and `src/orders/widget.ts` are tracked, so both ignores match, and
`src/app.ts` references the active `list-widgets` rule.

```yaml
# sgconfig.yml
ruleDirs:
  - rules

# rules/widgets.yml
id: list-widgets
language: TypeScript
rule:
  pattern: listWidgets()
ignores:
  - src/items.ts
  - 'src/orders/**/*.ts'

# src/items.ts
export const items = [];

# src/orders/widget.ts
export const widget = [];
```

```ts
// src/app.ts
// ast-grep-ignore: list-widgets -- intentional call here
listWidgets();
```

## Counterexample

```yaml
# sgconfig.yml
ruleDirs:
  - rules

# rules/widgets.yml
id: list-widgets
language: TypeScript
rule:
  pattern: listWidgets()
ignores:
  - src/missing.ts
  - 'retired/**/*.ts'
```

```ts
// src/app.ts
// ast-grep-ignore: deleted-rule
// ast-grep-ignore:
listWidgets();
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/ast-grep-ignore-freshness.md).
