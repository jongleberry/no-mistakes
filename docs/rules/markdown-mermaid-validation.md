# `markdown-mermaid-validation`

Validates Mermaid diagrams embedded in fenced code blocks in tracked `.md`,
`.markdown`, and `.mdx` files. The rule is opt-in and scans only the configured
repository or project scope.

## Why and when

Use this rule when diagrams are executable documentation: an invalid fence can
silently break rendering or make an architecture description misleading.

## What it catches

It parses Mermaid fences in the three supported Markdown extensions and reports
invalid diagrams or unclosed Mermaid fences at their opening fence line.

## Valid example

The complete `flowchart TD` fence below is valid and its closing delimiter gives
the parser an unambiguous diagram boundary.

The recognized extension set is intentionally fixed to those three Markdown
formats and is matched case-insensitively. `include` and `exclude` narrow both
the findings and the files prepared for parsing, but do not add custom
extensions.

````markdown
```mermaid
flowchart TD
  Request --> Validate --> Persist
```
````

## Counterexample

The finding reports the opening fence line. An unclosed Mermaid fence is
reported separately, because its diagram boundary cannot be determined safely.

````markdown
```mermaid
flowchart TD
  Request -->
```
````

The language name is case-insensitive, and GFM fences using tildes, longer
delimiters, block quotes, or list containers are validated. Other fenced code
languages are ignored.

## Related rules

[`markdown-structure-budget`](markdown-structure-budget.md) controls diagram
count in oversized documents; [`markdown-reachability`](markdown-reachability.md)
keeps the document discoverable.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-mermaid-validation.md).
