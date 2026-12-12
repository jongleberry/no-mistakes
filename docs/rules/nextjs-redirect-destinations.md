# `nextjs-redirect-destinations`

## Counterexample

```ts
// next.config.ts
export default { async redirects() { return [{ source: '/a', destination: '/gone', permanent: true }]; } };
```

## Why and when

Use this rule when rewrites and redirects must remain aligned with real App
Router pages as routes evolve.

## What it catches

It reports static redirect/rewrite destinations that cannot be matched to the
configured route inventory. If a returned entry cannot be recovered statically,
it reports incomplete extraction alongside any known missing destinations.

## Valid example

A redirect from `/a` to an existing `app/b/page.tsx` route passes.

```ts
// next.config.ts
export default { async redirects() { return [{ source: '/a', destination: '/b', permanent: true }]; } };

// app/b/page.tsx
export default function Page() { return null; }
```

## Related rules

[`nextjs-no-api-routes`](nextjs-no-api-routes.md) keeps route conventions
consistent; [`config-path-references`](config-path-references.md) checks static
paths in structured configuration.

Checks that Next.js `redirects()` destinations (and, by default, `rewrites()`)
resolve to real App Router pages. Stale destinations send users to 404s.

The rule does not assume a `web/` project layout. It reads `next.config.ts`,
`next.config.mjs`, or `next.config.js` at the configured root, or a path from
`configPath`. Pages come from `page.{tsx,ts,jsx,js}` under `appRoot` (default
`app`). `_`-prefixed segments are private and do not count as routes.
`(group)` and `@slot` segments unwrap.

For example, `/new` is valid with a staged `app/new/page.tsx`; with the option
enabled, the same page left untracked is a missing destination. Fix the finding
by adding the intended page to Git, removing the redirect, or targeting a tracked
route.

External destinations (`://`, `//`) and parameterized `:[A-Za-z]` destinations
are skipped. Query strings and hashes are stripped before matching. Dynamic
App Router segments use the same `[slug]`, `[...x]`, and `[[...x]]` matching
the same way this rule matches App Router segments.

If `redirects` or `rewrites` text exists but the extractor cannot find a
method/function body or string destinations, the rule reports extractor drift
instead of silently passing.

A config entry that does not itself contain `redirects` or `rewrites` is
followed one hop when it re-exports a relative default (`export { default }
from "./next-shared"`) or default-imports that binding and exports it
(`import nextConfig from "./next-shared"; export default nextConfig`). Every
default import is remembered and matched to the exported identifier, including
when another default import comes later. A specifier counts as having an
extension only when that extension is a JS or TS source extension. A dotted
basename such as `./next.shared` still receives those extensions, including
`next.shared.ts` and `next.shared/index.ts`. A `.js` / `.jsx` / `.mjs` /
`.cjs` specifier also resolves the TypeScript sibling. The shared file is then
checked with the same extractor. Configured TypeScript `paths` aliases such as
`@/next-shared` are also followed. A second hop, a package specifier,
`export * from`, `module.exports = require("./x")`,
and a wrapper such as `export default withPlugin(shared)` or `{ ...shared }`
are not followed. Two entries that delegate to the same shared module each
report that module's findings.

Counterexample: `next.config.ts` redirects `/old` to `/gone`, and
`app/gone/page.tsx` does not exist. A destination of `/secret` also fails when
the only page is `app/_secret/page.tsx`, because `_` segments are private.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/nextjs-redirect-destinations.md).
