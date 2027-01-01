# `no-mistakes/nextjs-no-static-title-on-not-found-page`

## Why

A static title can reveal a private page even when its access check returns a 404.
This rule checks literal titles in exported metadata when the default page function
calls Next.js `notFound` directly. It cannot see checks inside imported helpers.

## Disallowed

```js
// app/reports/page.js
import { notFound } from "next/navigation";
export const metadata = { title: "Audit log" };
export default function Reports() {
  if (!canRead()) notFound();
  return null;
}
```

## Allowed

```js
// app/reports/page.js
import { notFound } from "next/navigation";
export async function generateMetadata() {
  return canRead() ? { title: "Audit log" } : {};
}
export default function Reports() {
  if (!canRead()) notFound();
  return null;
}
```

## Related rules

[`nextjs-metadata-exports-location`](nextjs-metadata-exports-location.md)

## Options

Opt in on gated App Router pages with ESLint `files` globs. Public missing-item pages can otherwise match too.
`helpers` lists local import names that take a metadata object first (default empty).
`publicTitle` exempts the exact public 404 text when supplied.

```json
{ "no-mistakes/nextjs-no-static-title-on-not-found-page": ["error", {"helpers":["build"],"publicTitle":"Unavailable"}] }
```

## Fix

Move the title into `generateMetadata`, repeat the page access check and return `{}` on denial.

## Suppression

```js
// no-mistakes-disable-next-line nextjs-no-static-title-on-not-found-page -- Public catalog title
export const metadata = { title: "Catalog" };
```

Use `no-mistakes-disable-line` on the reported line or `no-mistakes-disable-file` before the first token for a file-wide exception.
