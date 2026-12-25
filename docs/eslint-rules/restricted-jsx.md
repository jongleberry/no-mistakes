# `no-mistakes/restricted-jsx`

## Why

Projects often forbid raw HTML landmarks or form controls owned by a layout or
design system, forbid unescaped inline `<script type="application/ld+json">`
tags, or require specific props on imported components. This opt-in,
single-file rule enforces those JSX policies with per-entry replacement
messages across ESLint and Oxlint.

Component targets match by import specifier and exported name (`imported`). One
component is often imported through both an alias and relative paths, so a target
can match the specifier by pattern instead of exactly. Modules are not resolved,
so default, renamed, namespace (`UI.Markdown`), TypeScript import-equals,
CommonJS `require`, and `const`-aliased imports are recognized while local
components that only share the name stay quiet.

## Disallowed

```tsx
import { Markdown } from "@acme/ui";
import * as UI from "@acme/ui";

export function Page({ text }: { text: string }) {
  return (
    <>
      <main />
      <input />
      <script type="application/ld+json">{}</script>
      <Markdown source={text} />
      <UI.Markdown source={text} lang={undefined} />
    </>
  );
}
```

## Allowed

```tsx
import { Field, Markdown } from "@acme/ui";
import { JsonLd } from "@acme/seo";

function LocalMarkdown({ source }: { source: string }) {
  return <p>{source}</p>;
}

export function Page({ text }: { text: string }) {
  return (
    <>
      <section />
      <Field />
      <JsonLd data={{}} />
      <script type="text/javascript">{}</script>
      <Markdown source={text} lang="en" />
      <LocalMarkdown source={text} />
    </>
  );
}
```

## Related rules

- [`restricted-api-usage`](restricted-api-usage.md) restricts configured API
  imports and calls.
- [`restricted-factory-usage`](restricted-factory-usage.md) reserves factory
  creation and re-export for configured owners.
- [`nextjs-no-manual-script-tags`](nextjs-no-manual-script-tags.md) prefers
  `next/script` over raw `<script>` tags in Next.js files.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/restricted-jsx.md)
