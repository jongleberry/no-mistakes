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
export function TagList({ initial }: { initial: Tag[] }) {
  const [tags, setTags] = useState(initial);
  return (
    <section>
      <h2>Tags</h2>
      <ul>
        {tags.map((tag) => (
          <li key={tag.id}>
            {tag.name}
            <button
              aria-label={`Remove ${tag.name}`}
              onClick={async () => {
                await removeTag(tag.id);
                setTags((all) => all.filter((t) => t.id !== tag.id));
              }}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
```
