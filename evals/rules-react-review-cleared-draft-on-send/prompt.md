---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-react, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```tsx
"use client";
export function CommentBox({ postId }: { postId: string }) {
  const [text, setText] = useState("");

  async function send() {
    const body = text;
    setText("");
    const res = await fetch(`/api/posts/${postId}/comments`, {
      method: "POST",
      body: JSON.stringify({ body }),
    });
    if (!res.ok) toast("Could not post your comment");
  }

  return (
    <>
      <textarea aria-label="Comment" value={text} onChange={(e) => setText(e.target.value)} />
      <button onClick={send}>Post</button>
    </>
  );
}
```
