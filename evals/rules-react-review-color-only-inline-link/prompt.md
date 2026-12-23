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
// Tailwind. Body text is text-gray-700; there is no global link style.
export function RefundNote() {
  return (
    <p className="text-gray-700">
      Refunds take five days. Read the{" "}
      <a href="/refunds" className="text-blue-700 no-underline hover:underline">
        refund policy
      </a>{" "}
      before you cancel.
    </p>
  );
}
```
