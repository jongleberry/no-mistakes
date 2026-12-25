---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
"use client";
export function PollCard({ poll }: { poll: Poll }) {
  return (
    <fieldset>
      <legend>{poll.question}</legend>
      {poll.options.map((option) => (
        <label key={option.id}>
          <input
            type="radio"
            name={`poll-${poll.id}`}
            value={option.id}
            onChange={() => castVote(poll.id, option.id)}
          />
          {option.label}
        </label>
      ))}
    </fieldset>
  );
}
```
