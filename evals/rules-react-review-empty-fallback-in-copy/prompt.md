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
export function AlbumCard({ album }: { album: { title: string; store?: { name: string } } }) {
  const storeName = album.store?.name ?? "";
  return (
    <article>
      <h3>{album.title}</h3>
      <p>{`Available on ${storeName}`}</p>
    </article>
  );
}
```
