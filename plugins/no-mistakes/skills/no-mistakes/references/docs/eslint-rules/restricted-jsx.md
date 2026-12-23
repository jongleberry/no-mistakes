# `no-mistakes/restricted-jsx`

## Why

Projects often forbid raw HTML landmarks or form controls owned by a layout or
design system, forbid unescaped inline `<script type="application/ld+json">`
tags, or require specific props on imported components. This opt-in,
single-file rule enforces those JSX policies with per-entry replacement
messages across ESLint and Oxlint.

Component targets match by exact import `source` and exported name (`imported`),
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

## Options

Configure `targets` as a non-empty array of entries. Scope files through your
normal ESLint or Oxlint flat-config `files` and `ignores` blocks. Invalid
options fail at config load.

Each entry requires `message` (a non-empty string naming the replacement) and
exactly one target selector:

- `element`: lowercase intrinsic JSX tag name (for example `"main"`, `"input"`,
  or `"script"`). Uppercase component names are rejected; match components with
  `imported` and `source` or `sourcePattern`.
- `imported` with exactly one of `source` or `sourcePattern`: the exported name
  (use `"default"` for default exports) and either the exact module specifier or
  a pattern for it. `sourcePattern` is a glob (`*` stays within one path segment,
  `**` crosses them) or a `/regex/`, tested against the specifier as written:
  `**/components/markdown` matches `@/components/markdown` and
  `../../components/markdown`, not a barrel such as `@/components`. A pattern
  that does not compile fails the rule when it loads. Matches named, renamed, default,
  namespace member (`UI.Markdown`), TypeScript `import = require`, CommonJS
  `require`, and immutable `const` alias or destructured bindings. Local and
  shadowed components stay quiet.

Each entry performs one of three checks:

- **Forbid element/component**: omit `attribute`, `value`, `requiredProp`, and
  `reportSpread`.
- **Forbid when an attribute has a literal value**: set both `attribute`
  (attribute name) and `value` (`string | number | boolean | null`). Matches
  string attributes, literals in braces, static no-substitution templates,
  TypeScript expression wrappers, boolean shorthand (`true`), and unary `+`/`-`
  numbers. Unreadable attribute values and attributes followed by a spread
  count as no match.
- **Require a prop**: set `requiredProp` (prop name). Reports when the prop is
  omitted or set to `undefined`, `void 0`, or an immutable `const` initialized
  to `undefined`. When `requiredProp` is `"children"`, non-empty nested JSX
  content (text other than whitespace that spans lines, an element, a fragment,
  a spread child, or an expression) also satisfies the prop. A spread that might
  supply or overwrite the prop is quiet by default; set `reportSpread: true` on
  the entry to report it and require the prop to be written explicitly after any
  spread.

```json
{
  "no-mistakes/restricted-jsx": [
    "error",
    {
      "targets": [
        {
          "element": "main",
          "message": "The layout already owns <main>."
        },
        {
          "element": "input",
          "message": "Use Field from @acme/ui instead of raw <input>."
        },
        {
          "element": "script",
          "attribute": "type",
          "value": "application/ld+json",
          "message": "Use JsonLd from @acme/seo instead of a raw JSON-LD <script>."
        },
        {
          "source": "@acme/ui",
          "imported": "Markdown",
          "requiredProp": "lang",
          "message": "Pass lang on <Markdown> from @acme/ui."
        }
      ]
    }
  ]
}
```

## Fix

Replace the forbidden JSX element with the configured component or helper, or
pass the required prop explicitly after any spread attribute.

## Suppression

Use `no-mistakes-disable-file`, `no-mistakes-disable-line`, or
`no-mistakes-disable-next-line`. Qualified `no-mistakes/restricted-jsx` is also
accepted.

```tsx
{/* no-mistakes-disable-next-line restricted-jsx -- layout root */}
<main />
```
