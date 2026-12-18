---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-observability, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this PR description before i approve the deletion

> Removes `retryExhaustedHandler` and the `payment.retry_exhausted`
> path. I searched our log index for the last 30 days:
> `service:payments @event:payment.retry_exhausted` returned 0
> results, so the path is unreachable and safe to delete. The
> payments service moved to the new log pipeline on the 18th.
