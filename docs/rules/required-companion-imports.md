# `required-companion-imports`

Requires selected source files to have at least one companion file matching a
configured glob, and requires that companion file to import the expected source
specifier.

## Why and when

Use this rule when a source type must be accompanied by a test, story, or other
ownership file that imports it through one canonical specifier.

## What it catches/requires

Each selected source must have a matching companion file whose import satisfies
the configured `specifierTemplate`.

## Valid example

```tsx
// src/components/Button.tsx
export default function Button() { return null; }

// src/components/Button.stories.tsx
import Button from "@/components/Button";
```

## Counterexample

`Button.stories.tsx` exists but imports `./Button` while the configured
`specifierTemplate` requires `@/components/Button`.

```tsx
// src/components/Button.tsx
export default function Button() { return null; }

// src/components/Button.stories.tsx
import Button from "./Button";
```

## Related rules

[`require-storybook-stories`](require-storybook-stories.md) checks component
story reachability; [`required-local-docs`](required-local-docs.md) checks the
presence of local documentation.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/required-companion-imports.md).
