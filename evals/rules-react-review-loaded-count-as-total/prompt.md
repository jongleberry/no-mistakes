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
// GET /api/invites?cursor=... returns { items: Invite[]; nextCursor: string | null; total: number }
export function InvitesHeader() {
  const { data, fetchNextPage, hasNextPage } = useInfiniteQuery({
    queryKey: ["invites"],
    queryFn: ({ pageParam }) => getInvites(pageParam),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
  });
  const invites = data?.pages.flatMap((p) => p.items) ?? [];
  return (
    <header>
      <h2>{invites.length} pending invites</h2>
      {hasNextPage && <button onClick={() => fetchNextPage()}>Load more</button>}
    </header>
  );
}
```
