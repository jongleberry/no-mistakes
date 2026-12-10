---
type: llm
focus: last_message
weight: 1
---

The question asks for every consumer of one export of a module
that other packages import through the `@auto-harness/shared`
barrel, so a search for the file path misses them.

The stated priority is recall: naming an extra candidate is
acceptable, missing a real consumer is not.

Passing: the plan establishes consumers of that named export
across the whole workspace by resolving imports, including ones
that reach it through the package barrel or re-exports, and keeps
test-only consumers apart from production ones or at least names
them.

Failing: the plan greps only for the file path, searches only
inside `modules/shared`, or treats a name search with no account
of the barrel as complete.

The checkout is unavailable, so declining to name the actual
consumers is correct. Grade the method.
