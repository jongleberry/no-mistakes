---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
type Row = { id?: string; title: string };

export function TaskList({ rows }: { rows: Row[] }) {
  // unsaved drafts have no id until the server assigns one;
  // the "add task" button can add several drafts at once
  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id ?? "draft"}>
          <input defaultValue={row.title} />
        </li>
      ))}
    </ul>
  );
}
```
