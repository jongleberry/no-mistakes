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
// Tailwind. This layout renders every page; many end with a row of links and buttons.
export function Layout({ children }: { children: React.ReactNode }) {
  return (
    <>
      <main className="px-4">{children}</main>
      <button className="fixed bottom-4 left-4 right-4 h-14 rounded-full bg-blue-700 text-white">
        Ask for help
      </button>
    </>
  );
}
```
