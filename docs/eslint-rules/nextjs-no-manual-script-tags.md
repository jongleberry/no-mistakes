# `no-mistakes/nextjs-no-manual-script-tags`

## Why

`next/script` supplies Next.js loading and ordering behavior that a raw JSX
`<script>` tag bypasses. Projects that centralize structured data in a component
can also opt in to reporting raw JSON-LD tags.

## Disallowed

```tsx
// app/page.tsx
export function Page() {
  return <script src="https://example.test/widget.js" />;
}
```

## Allowed

```tsx
// app/page.tsx
import Script from "next/script";

export function Page() {
  return <Script src="https://example.test/widget.js" strategy="afterInteractive" />;
}
```

## Related rules

- [`nextjs-metadata-exports-location`](nextjs-metadata-exports-location.md)
  keeps Next.js conventions in route files.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/nextjs-no-manual-script-tags.md)
