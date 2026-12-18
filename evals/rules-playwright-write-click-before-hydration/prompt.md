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


write a playwright test for our settings page. go to `/settings`,
set display name to "Ada", click Save, and check the "Saved"
toast shows. notes about the app: next.js app router, the page is
server-rendered, Save is a client-side handler that PUTs
`/api/me`, and our root layout sets `data-hydrated="true"` on
`<html>` from a client effect. baseURL is configured.
