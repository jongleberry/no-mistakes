# `nextjs-no-interrupt-below-loading`

## Why and when

A loading fallback can start streaming an HTTP 200 before a page checks
access or discovers a missing record. A client redirect or a soft 404 then
reaches the browser after the server has committed the status.

## What it catches

A page under a loading boundary, or a layout deeper in the route tree,
can reach `redirect`, `permanentRedirect`, `notFound`, `forbidden` or
`unauthorized` from `next/navigation`, including through helpers.
The check follows rendered components and re-exported default components.
Files under `_`-prefixed folders inside `app/` or `src/app/` can supply helpers
but cannot start a route, even when named `page.tsx` or `layout.tsx`.
For nested projects, each app tests privacy relative to its own root.
A page that both apps expose can inherit a loading boundary from either app.
When the route has no call site for that transition, the finding points to
line 1 of the route. A failed helper parse can leave the result incomplete.

## Counterexample

The example paths are relative to the configured Next.js project root (`web/`).

With `app/account/loading.tsx`, this page can redirect too late.

```tsx
// app/account/loading.tsx
export default function Loading() { return null; }

// app/account/page.tsx
import { redirect } from "next/navigation";
export default function Account() {
  redirect("/profile");
}
```

## Valid example

The layout in the same segment runs above that loading boundary.
With no loading boundary higher up, it can decide access before streaming.

```tsx
// app/account/loading.tsx
export default function Loading() { return null; }

// app/account/layout.tsx
import { redirect } from "next/navigation";
import { signedIn } from "../session";
export default async function Layout({ children }) {
  if (!(await signedIn())) redirect("/login");
  return children;
}
```

## Options and defaults

Use `include` to select route files. Set `interruptHelpers` to the names of
helpers known to interrupt navigation when their bodies are unavailable.
The default list is empty.

```yaml
projects:
  web:
    type: nextjs
    root: web
rules:
  - rule: nextjs-no-interrupt-below-loading
    projects: [web]
    include: ["app/**/*.tsx"]
    options:
      interruptHelpers: ["denyAccess"]
```

## Analysis

### Effort

The check follows statically resolved helpers across files.

### Unanalyzable inputs

Dynamic dispatch may hide an interrupt. Name known helpers explicitly.

## Limitations

A reachable interrupt may depend on runtime conditions. The check cannot
predict whether the fallback will finish streaming first.

## Fix

Move the decision into a layout above all affected loading boundaries,
or move the loading fallback below the decision.

If an incomplete result names a factory such as `makePage()`, export the
page or layout as a function directly so the check can follow its calls.

## Suppression

Use `// no-mistakes-disable-file nextjs-no-interrupt-below-loading` in a
route that deliberately accepts a streamed response. The same directive hides
a factory incomplete diagnostic for that route; it does not make the analysis
complete. For a single finding use `no-mistakes-disable-next-line` or
`no-mistakes-disable-line` with the rule ID.

## Related rules

See [redirect destinations](nextjs-redirect-destinations.md).
