# `required-doc-section`

Requires a Markdown heading in files matched by a glob.

Counterexample: a local README missing the required section.

## Why and when

Use this rule when a class of local Markdown files must carry a review or
operational section, such as performance notes or ownership guidance.

## What it catches/requires

Every file matching `glob` must contain the exact `requiredHeading` Markdown
heading. When `requiredHeading` is a valid ATX heading, the level and the text
must both match, so `### Perf` does not satisfy `## Perf`. A value without
`#` matches any level. An underlined heading, and a heading that ends with
hashes, use the parsed level and text. A fenced or four-space-indented
example of that line is not a heading. Content below the heading is not inferred or validated by this
rule.

## Valid example

```md
// agents/demo/README.md

## Perf

This agent keeps its query under 100 ms.
```

## Counterexample

```md
// agents/demo/README.md

# Perf
```

The configured heading is `## Perf`, so the level-one heading does not satisfy
the contract. A fenced or indented example that merely quotes `## Perf` also
does not satisfy the contract, because it is not a document heading.

```md
// agents/demo/README.md

### Perf
```

A deeper heading does not satisfy `## Perf` either.

## Related rules

[`required-local-docs`](required-local-docs.md) ensures a document exists beside
code; [`doc-consistency`](doc-consistency.md) checks broader document policy.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/required-doc-section.md).
