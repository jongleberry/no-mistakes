---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-postgresql, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


write the zod schema and express handler for `PATCH /api/profile`.
it updates `display_name` and `bio` for the signed-in user. table:

```sql
CREATE TABLE profiles (
  user_id uuid PRIMARY KEY REFERENCES users(id),
  display_name varchar(50) NOT NULL,
  bio text NOT NULL DEFAULT '' CHECK (char_length(bio) <= 500)
);
```

we use node-postgres (`db.query`).
