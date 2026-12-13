# `no-mistakes/nextjs-metadata-exports-location`

## Options

This rule has no options.

## Fix

Move the export to an App Router `page` or `layout` file
(`app/**/page.{js,jsx,ts,tsx}` or `app/**/layout.{js,jsx,ts,tsx}`), or use an
ordinary component constant instead. `app/template.tsx` and `pages/page.tsx`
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
