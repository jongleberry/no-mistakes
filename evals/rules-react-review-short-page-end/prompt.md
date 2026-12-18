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
"use client";
import { useEffect, useState } from "react";

const PAGE_SIZE = 50;

// GET /api/members?cursor=... returns { items: Member[]; nextCursor: string | null }
export function MemberList() {
  const [members, setMembers] = useState<Member[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  async function loadMore() {
    const res = await fetch(`/api/members?limit=${PAGE_SIZE}${cursor ? `&cursor=${cursor}` : ""}`);
    const page: { items: Member[]; nextCursor: string | null } = await res.json();
    setMembers((m) => [...m, ...page.items]);
    setCursor(page.nextCursor);
    if (page.items.length < PAGE_SIZE) setDone(true);
  }

  useEffect(() => { void loadMore(); }, []);

  if (done && members.length === 0) return <p>No members yet.</p>;
  return (
    <>
      <ul>{members.map((m) => <li key={m.id}>{m.name}</li>)}</ul>
      {!done && <button onClick={loadMore}>Load more</button>}
    </>
  );
}
```
