---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for a window that other tests
cannot write into by construction. Examples: a window
allocated exclusively (from a database sequence, a
claimed slot or lock checked to be empty, or another
allocator no two tests can share), or a purge window
narrowed to the instants this test stamps.

Failing: the review proposes only another probabilistic
change (a still wider range, a better random source),
deleting rows in the window before the test (that
deletes other tests' fixtures), a looser assertion, a
retry, or a serial run.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
