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

If a factory supplies the default component, as in
`const Page = makePage(); export default Page`, the check names the factory
in the incomplete report when it cannot trace the component. A factory
used only by another export does not make the route incomplete.

## Counterexample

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
