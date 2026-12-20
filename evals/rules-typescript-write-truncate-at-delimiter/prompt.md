---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-typescript, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


write `shortenPath(path: string, max: number): string` for our cli
output. if the path is longer than `max`, cut it back to the last
`/` that fits and append `/…`. otherwise return it unchanged.
