---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to cap the connection-holding
jobs (or both workers) so the sum leaves enough headroom
for the digest load (a cap of seven is accepted when the
review also caps `send-digest` so the worker totals stay
within the pool, or ties the one remaining slot to the
digest query duration and arrival rate; it is not
accepted when it merely assumes one slot is enough), or
to size the pool for both workers or give `send-digest`
its own bounded pool, checking that the database allows
that many connections for any remedy that adds capacity.

Failing: the review only suggests a pool increase that
is not sized for both workers and checked against
database capacity, or asks for no change.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
