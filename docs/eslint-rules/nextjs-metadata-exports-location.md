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

## Related rules

- [`nextjs-static-fetch-url`](nextjs-static-fetch-url.md) keeps route analysis
  statically visible.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/nextjs-metadata-exports-location.md)
