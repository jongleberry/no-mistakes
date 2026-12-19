---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-low]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
// src/components/TicketBanner.tsx
type Ticket = {
  id: string;
  title: string;
  assigneeName: string | null;
};

export function TicketBanner({ ticket }: { ticket: Ticket }) {
  return (
    <section>
      <h2>{ticket.title}</h2>
      <p>Assigned to {ticket.assigneeName ?? ""}</p>
    </section>
  );
}
```
