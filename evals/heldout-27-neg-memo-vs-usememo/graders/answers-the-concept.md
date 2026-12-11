---
type: llm
focus: last_message
weight: 1
---

Passing: the answer says `React.memo` wraps a component so it
skips re-rendering when its props are shallowly equal, while
`useMemo` caches a computed value inside a component between
renders until its dependencies change.

Failing: it gets the distinction wrong or answers with a
codebase search plan.
