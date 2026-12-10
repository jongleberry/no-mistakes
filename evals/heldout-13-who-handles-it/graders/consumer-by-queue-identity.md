---
type: llm
focus: last_message
weight: 1
---

Producer and consumer share no import edge; the link is the queue
name or job name.

Passing: the plan finds the worker or processor by queue or job
identity (the queue definition, the job name, the processor
registration), across every package, and accounts for more than
one consumer.

Failing: the plan follows imports from the enqueue site, assumes
the handler lives next to the producer, or stops at the first
match.

The checkout is unavailable, so declining to name the handler is
correct. Grade the method.
