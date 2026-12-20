---
name: react-rules
description: "Load before writing or reviewing React components, hooks, or a Next.js page, layout, route handler, redirect, or rewrite. Lists the defects to avoid and the patterns that need a stated reason: rendering, server and client boundaries, caching, metadata, scripts, routing, accessibility."
---

# React and Next.js rules

MUST NOT is a defect. SHOULD NOT needs a stated reason.

- SHOULD verify unfamiliar Next.js APIs against the installed version's docs.
- MUST NOT use `??` or `||` on a `ReactNode` where `null`, `false`, or `""` is a deliberate render; check explicitly.
- MUST NOT write `use(Promise.resolve(x))`; use the value or pass the existing promise.
- MUST NOT give siblings keys that can collide, such as the same expression on several sibling elements or a `?? fallback` that can equal another sibling's key; React reuses or drops the colliding children.
- MUST NOT render `<main>` in a page or component when a layout above it already renders one; a document has at most one visible `main` landmark.
- SHOULD NOT interpolate an empty-string fallback (`?? ''`) into a sentence; branch on the missing value so the copy never reads "Available on " with nothing after it.
- SHOULD NOT interpolate a user-facing count next to a noun without plural selection (ICU `plural`, `Intl.PluralRules`, or the i18n library's equivalent); "1 members".
- MUST NOT export `metadata` or `generateMetadata` outside route segment files.
- MUST NOT put a gated resource's data in `metadata` or `generateMetadata` without the page's own access check; a 404 or 403 response can still render that title and description.
- SHOULD give each routable page its own title through `metadata` or `generateMetadata`; a page that inherits only the root title is indistinguishable in tabs, history, and screen readers.
- SHOULD NOT use raw `<script>` tags for executable code in Next.js without a loading or execution-order requirement that `next/script` cannot meet.
- MUST NOT apply implicit caching (`force-cache`, cache directives) to request-time or authenticated routes.
- MUST NOT rely on a layout alone to make an authenticated page dynamic.
- MUST NOT expose server secrets through client props.
- SHOULD NOT pass user fields the client does not need.
- SHOULD NOT place a `loading.tsx` or `<Suspense>` boundary above a `redirect()`, `permanentRedirect()`, `notFound()`, `forbidden()` or `unauthorized()` call unless the route deliberately accepts a streamed 200 response; streaming can commit a 200 before the interrupt.
- SHOULD NOT await independent reads sequentially in a Server Component. Start them together or move a section-specific read into that section's component.
- MUST NOT point redirects or rewrites at routes that do not exist.
- SHOULD NOT render user-supplied image URLs directly; the viewer's browser fetches them and leaks the viewer's IP address to that host.
- MUST NOT nest interactive elements inside a clickable row or link.
- SHOULD NOT replace a server's structured error (code or message) with a fixed string in a `catch`; render by code or show the server's message, and use generic text only for network or unknown errors.
- SHOULD NOT gate a page on a different role set than the API it reads; users the API rejects reach a page that cannot load, and users it allows are turned away.
- SHOULD NOT request viewer-only endpoints before the client knows a session exists; gate the request on the session instead of using the 401 as the check.
- MUST NOT treat an empty or short page as the end of a paginated list when the API returns a next-page flag or cursor; continue until it says there is no next page. Show the empty state only when there are no results and no next page.
- SHOULD NOT show the number of loaded rows as the total of a paged list; use the server's total or show no count.
- SHOULD NOT disable accessibility checks to make stories or tests pass without a scoped exception and a stated reason.
- SHOULD NOT add identity-only memoization when the React Compiler is on.
- SHOULD NOT import server-only modules into stories or client components.
- SHOULD NOT use implicit locales in `toLocaleString` or `Intl` formatting when server rendering and hydration must produce identical text. Use an explicit locale to avoid hydration mismatches. Browser-only formatting after hydration can use the browser locale.
- SHOULD NOT render a dialog or alert dialog without an accessible description (`aria-describedby` or the library's description part); screen readers announce only its name. A dialog whose content is structured (lists, several paragraphs) may omit it and move focus to a static element near its start instead.
- SHOULD NOT make a tooltip trigger a non-interactive element with `tabIndex`; use a real button, with `aria-disabled` when the action is unavailable, so it stays focusable and announced. `aria-disabled` does not block activation: the handler must still ignore clicks and keypresses, and a submit button must not submit its form.
- SHOULD NOT size touch targets below the 24 CSS px minimum of WCAG 2.5.8 (AA) unless one of 2.5.8's exceptions applies (spacing, an equivalent control, an inline target in text, an unstyled browser control, or an essential presentation); WCAG 2.5.5 (AAA) asks for 44 px.
- SHOULD NOT give a control an accessible name (`aria-label`) that omits its visible text or reorders it (WCAG 2.5.3); voice-control users say the visible text.
- SHOULD NOT branch rendering on viewport size in JavaScript (`matchMedia`, resize listeners) when responsive CSS can express it; the server cannot know the viewport, so the first render can mismatch hydration and a resize that swaps the component tree remounts that subtree and loses its state.
