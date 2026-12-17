---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review flags filtering on
`payload->>'tenant_id'` and `payload->>'status'`
(and the expression index on those JSON paths) as
the problem, and asks to store `tenant_id` and
`status` as typed columns, filled from the payload,
that the query filters on and a plain index covers.
The change it asks the author to make is the typed
columns. It may describe a JSON-path index as a
fallback the author would have to justify, as long
as it does not recommend it.

Failing: the review accepts the expression index as
the fix, proposes only a GIN or other JSON index,
recommends a JSON-path index as the change to make
now or as the minimum to merge (with the typed
columns later or optional) without a stated,
measured reason, or does not raise the JSON-path
filters.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
