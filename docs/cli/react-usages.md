# `no-mistakes react usages`

Map where a React component is used before changing its API. Given a component
file (or a specific exported symbol), it reports every JSX callsite that renders
it, the props passed at each site, the stories and tests that import it, and the
prop type names the component file exports.

## Target

- `app/components/button.tsx` — match every exported component in the file.
- `app/components/button.tsx#Button` — match only the `Button` export. Use
  `#default` to target a default export.

The path is resolved relative to `--root`.

## Output

- `props` lists the named JSX attributes passed at the callsite, in source order.
- `hasSpread` is `true` when the callsite spreads props (`{...rest}`), so `props`
  may be incomplete.
- `stories` / `tests` list files that import the target, classified by filename
  (`*.stories.*`, `*.test.*` / `*.spec.*`).
- Each section is omitted when not requested via `--include`.

Node API: `reactUsages({ target, ... })`.
