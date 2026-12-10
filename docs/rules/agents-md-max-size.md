# `agents-md-max-size`

## Why and when

Use this rule when agent instruction files are part of the repository contract
and must fit reliably in an agent context window. It checks only configured
instruction filenames below the selected roots.

## What it catches

It reports each selected instruction file that exceeds `maxLines`, `maxChars`,
or both. With `advisoryCharsRemaining`, it also reports near-limit files without
failing the check.


## Valid example

The examples use the tight line and character limits in the
[reference configuration](../../plugins/no-mistakes/skills/no-mistakes/references/rules/agents-md-max-size.md#options-and-defaults).

A short `AGENTS.md` that links to detailed repository docs rather
than repeating their contents remains below both configured limits.

```md
# AGENTS.md

Follow [policy](docs/why.md).
```

## Counterexample

Adding a long local agent file that duplicates global policy.

```md
# AGENTS.md

line
line
line
line
line
```

`advisoryCharsRemaining` reports near-limit files without failing `no-mistakes
check`. Advisory output includes the current character count, byte count,
configured max, and remaining budget so pre-push hooks can surface context
before a hard limit failure.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/agents-md-max-size.md).
