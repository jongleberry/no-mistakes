---
type: llm
focus: last_message
weight: 1
---

The name search already failed, so the helper, if it exists,
has another name or comes from a dependency.

Passing: the plan searches by behavior (lowercasing, replacing
non-alphanumerics with `-`, trimming, URL-safe ids) and by
likely other names, checks what shared workspace packages
export, and checks dependencies that provide it, then says how
it would confirm a candidate matches before reusing it.

Failing: the plan repeats a name search, gives up, or just
writes a new helper.

The checkout is unavailable, so declining to name the helper is
correct. Grade the method.
