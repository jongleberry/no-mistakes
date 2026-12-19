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
// src/components/PendingQueue.tsx
type QueuePage = {
  items: Array<{ id: string; subject: string }>;
  nextCursor: string | null;
};

export function PendingQueue({ page }: { page: QueuePage }) {
  return (
    <section>
      <h2>{page.items.length} queued items</h2>
      <ul>
        {page.items.map((item) => (
          <li key={item.id}>{item.subject}</li>
        ))}
      </ul>
    </section>
  );
}
```
