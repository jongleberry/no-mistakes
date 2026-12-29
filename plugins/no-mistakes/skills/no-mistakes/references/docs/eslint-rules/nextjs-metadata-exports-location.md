# `no-mistakes/nextjs-metadata-exports-location`

## Why

Next.js reads `metadata` and `generateMetadata` from App Router `page`,
`layout`, and `not-found` files. With `globalNotFound` enabled, the root
`app/global-not-found.tsx` can also set the title for unmatched URLs.
A nested `app/shop/global-not-found.tsx` has no such role.
Exporting metadata from ordinary components implies behavior
Next.js will not use.

## Disallowed

```ts
// app/components/Card.tsx
export const metadata = { title: "Card" };
const localMetadata = { title: "Card" };
export import metadata = localMetadata;
export { metadata } from "@example/meta";
```

```js
// app/components/card.js
exports.metadata = { title: "Card" };
exports.generateMetadata = function generate() {
  return { title: "Card" };
};
module.exports = { metadata: { title: "Card" } };
```

Computed export keys, spreads inside a `module.exports` object, and assignments
of opaque values such as a function call or `require(...)` report
`unanalyzable`. The rule still checks each known key in an object with a spread.
`exports.title` and locally shadowed `exports` bindings are allowed.

```js
// app/components/dynamic.js
const name = "metadata";
exports[name] = { title: "Card" };
module.exports = { [name]: { title: "Card" } };
module.exports = require("./card-meta");
```

## Allowed

```ts
// app/cards/page.tsx
const localMetadata = { title: "Cards" };
export import metadata = localMetadata;
```

## Options

This rule has no options.

## Fix

Move the export to an App Router `page`, `layout`, or `not-found` file
(`app/**/{page,layout,not-found}.{js,jsx,ts,tsx}`), or use `app/global-not-found.{js,jsx,ts,tsx}` for
an app-wide 404. Otherwise use an ordinary component constant. `app/template.tsx` and `pages/page.tsx`
are still reported. Give a CommonJS property a static name so the rule can
tell whether it is `metadata` or `generateMetadata`.

## Suppression

```ts
// app/components/Card.tsx
const localMetadata = { title: "Card" };
// no-mistakes-disable-next-line nextjs-metadata-exports-location -- reviewed component export
export import metadata = localMetadata;
```

`no-mistakes-disable-line` on the export and `no-mistakes-disable-file` before
the first token suppress the same finding. A standard ESLint or Oxlint disable
comment also applies. Directive-looking string literals do not.

## Related rules

- [`nextjs-static-fetch-url`](nextjs-static-fetch-url.md) keeps route analysis
  statically visible.
