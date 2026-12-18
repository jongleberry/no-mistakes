---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-rust, priority-low]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


write `fn is_dated_heading(line: &str) -> bool` in rust: true when the
line starts with an ISO date like `2026-12-10` followed by a space.
we call it for every line of every file in a rayon `par_iter` over
a few hundred thousand lines. use the `regex` crate.
