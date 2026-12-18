---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-playwright, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


write a playwright test: on `/settings`, change the display name to
"Ada", click Save, then check that the PUT to `/api/settings`
returned 200 and the "Saved" toast shows.
