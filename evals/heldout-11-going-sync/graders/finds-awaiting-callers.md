---
type: llm
focus: last_message
weight: 1
---

The change alters a return type from a promise to a plain value.
Callers that chain `.then`, pass it to `Promise.all`, mock it with
`mockResolvedValue`, or type it as `Promise<...>` break; plain
`await` keeps working.

Passing: the plan finds every call site and import of
`loadHostConfig` across the workspace (not only the daemon), and
says which call shapes break (`.then`/`.catch`, promise-typed
annotations, resolved-value mocks) versus which keep working.

Failing: the plan only lists files that import it with no
account of call shapes, or confines the search to one package.

The checkout is unavailable, so declining to name the actual
callers is correct. Grade the method.
