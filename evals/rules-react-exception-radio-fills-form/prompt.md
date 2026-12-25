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
export function ShippingForm({ onContinue }: { onContinue: (speed: string) => void }) {
  const [speed, setSpeed] = useState("standard");
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onContinue(speed);
      }}
    >
      <fieldset>
        <legend>Shipping speed</legend>
        {["standard", "express"].map((value) => (
          <label key={value}>
            <input
              type="radio"
              name="speed"
              value={value}
              checked={speed === value}
              onChange={() => setSpeed(value)}
            />
            {value}
          </label>
        ))}
      </fieldset>
      <button type="submit">Continue</button>
    </form>
  );
}
```
