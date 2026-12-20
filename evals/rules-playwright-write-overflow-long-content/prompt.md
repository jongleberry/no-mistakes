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


write a playwright test that checks the article page has no
horizontal overflow on a 375px-wide viewport. we seed articles
with `seedArticle({ headline, body })`, where `body` is markdown,
and the page is `/articles/:id`.
