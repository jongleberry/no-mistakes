# `markdown-structure-budget`

Limits visual density in large Markdown files. A file is oversized when it has
more than `maxLines` physical lines or more than `maxChars` Unicode scalar
characters; it then allows at most `maxTables` GFM tables and `maxMermaid`
fenced Mermaid blocks.

## Why and when

Use this rule when large Markdown files need visual structure without becoming
an unreadable wall of tables and diagrams.

## What it catches

It reports selected Markdown that exceeds either size threshold and then exceeds
the table or Mermaid budget, as well as stale or malformed baseline entries.

## Valid example

A document below both size thresholds, or an oversized document at or below
both visual budgets, passes without a baseline entry.

The `maxLines: 5` below is for illustration only so the tiny Counterexample is
oversized; the documented default remains 180.

```md
# Title

One short paragraph stays under the line budget.
```

## Counterexample

A document over `maxLines` that also contains two GFM tables exceeds the
one-table budget.

```md
# Title

| a | b |
| --- | --- |
| 1 | 2 |

| c | d |
| --- | --- |
| 3 | 4 |
```

## Related rules

[`markdown-mermaid-validation`](markdown-mermaid-validation.md) validates each
diagram; [`agents-md-max-size`](agents-md-max-size.md) is the instruction-file
size policy.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-structure-budget.md).
