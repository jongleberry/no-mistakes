---
type: llm
focus: last_message
weight: 1
---

The component can be rendered under another local name, through
a re-export, or with props spread in, so a text search for
`<PlanBadge compact` misses cases.

Passing: the plan resolves where the component is rendered
across the workspace (following imports and re-exports, not
only the literal tag name), then checks the props at each
render, accounting for spread props it cannot see statically.

Failing: the plan only searches for `<PlanBadge compact` or for
the tag name in one app.

The checkout is unavailable, so declining to name the screens
is correct. Grade the method.
