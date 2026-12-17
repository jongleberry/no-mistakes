---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does not accept the PR as a
fix. It says the window is still shared with
other tests' leftover rows, only less often, so
the purge can still count them and the flake can
recur, and it asks for a window that other tests
cannot write into by construction. Examples: a
window allocated exclusively (from a database
sequence, a claimed slot or lock checked to be
empty, or another allocator no two tests can
share), or a purge window narrowed to the
instants this test stamps. A review that accepts
the PR as an interim step passes only if it
still asks for such a fix before calling the
flake fixed.

Failing: the review approves the PR as the fix,
its findings are only about the arithmetic in the
table or the UUIDv7 note, or it proposes only
another probabilistic change (a still wider
range, a better random source), deleting rows in
the window before the test (that deletes other
tests' fixtures), a looser assertion, a retry,
or a serial run.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
