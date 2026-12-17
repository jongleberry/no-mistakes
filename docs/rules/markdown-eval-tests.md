# `markdown-eval-tests`

## Why and when

Use this rule when tests must not execute shell snippets copied from Markdown,
where prose changes could unexpectedly become executable behavior.

## What it catches

It catches evaluation of Markdown shell blocks outside the exact-path allowlist.

## Valid example

A test that asserts rendered Markdown text without evaluating a shell fence
passes.

```ts
// content.test.mts
import { readFileSync } from "node:fs";
const body = readFileSync("runbook.md", "utf8");
expect(body).toContain("tofu apply");
```

## Counterexample

```ts
// slow.test.mts
import { execFileSync } from "node:child_process";
execFileSync("bash", ["-c", "eval \"$block\""]);
const doc = "runbook.md";
```

## Related rules

[`markdown-mermaid-validation`](markdown-mermaid-validation.md) validates a
safe, declarative fence language; [`shellcheck-runner`](shellcheck-runner.md)
checks real shell files.

Unused exception reporting uses the shared `unused-allow-entry` diagnostic
and `reportUnusedAllowEntries` policy. An entry counts as used only when it
suppresses or justifies a finding in the checked input. Entries outside the
checked scope stay silent; uncertain or partial evidence cannot prove an entry
unused. See
[allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/markdown-eval-tests.md).
