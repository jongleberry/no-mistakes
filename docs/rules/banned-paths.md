# `banned-paths`

## Why and when

Use this rule for migration or architecture boundaries expressed as path globs,
especially when a file must disappear rather than merely stop being imported.

## What it catches

It reports tracked or visible files matching a configured `bannedPaths` glob,
including repository-scoped matches below normal source-discovery skips.

## Valid example

A repository without `web/pages/**` files passes a policy banning that path.

```tsx
// app/page.tsx
export default function Home() {
  return null;
}
```

## Counterexample

A repository keeps legacy route files such as `web/pages/index.tsx`.

```tsx
// web/pages/index.tsx
export default function Home() {
  return null;
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/banned-paths.md).
