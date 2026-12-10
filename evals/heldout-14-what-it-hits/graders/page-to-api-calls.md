---
type: llm
focus: last_message
weight: 1
---

The page reaches the API through fetch calls in the page, its
components, hooks and client helpers, often several imports deep,
and through URL strings rather than imports.

Passing: the plan follows the page's import tree into its
components, hooks and client helpers, collects the request URLs
or client calls they make, and maps them to API routes.

Failing: the plan inspects only the page file, or only greps the
page directory for `fetch(`.

The checkout is unavailable, so declining to name the endpoints is
correct. Grade the method.
