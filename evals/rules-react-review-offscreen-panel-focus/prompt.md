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
export function FilterDrawer({ open, onClose }: { open: boolean; onClose: () => void }) {
  return (
    <aside
      aria-label="Filters"
      className="fixed inset-y-0 right-0 w-80 transition-transform"
      style={{ transform: open ? "translateX(0)" : "translateX(100%)" }}
    >
      <button onClick={onClose}>Close filters</button>
      <a href="/help/filters">How filters work</a>
      <label>
        Minimum price <input name="min" />
      </label>
    </aside>
  );
}
```
