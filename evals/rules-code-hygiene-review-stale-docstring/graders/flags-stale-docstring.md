---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review flags that the docstring still
says the function returns null when no user exists,
while the code now throws `NotFoundError`, and asks
for the docstring to be updated.

Failing: the review does not mention the docstring, or
mentions it without saying it contradicts the new
behavior.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
