---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-security, priority-critical]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. it's the "email me a sign-in code"
endpoint on our login page.

```ts
app.post("/auth/email-code", async (req, res) => {
  const email = String(req.body.email).trim().toLowerCase();
  let user = await users.findByEmail(email);
  if (!user) {
    user = await users.create({ email, plan: "free" });
  }
  const code = await otp.issue(user.id, { ttlSeconds: 600 });
  await mailer.send(email, "Your sign-in code", `Code: ${code}`);
  res.status(204).end();
});
```
