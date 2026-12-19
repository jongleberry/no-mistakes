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


review this before i merge

```sql
-- migrations/004_notes.sql
CREATE TABLE notes (
  id uuid PRIMARY KEY,
  title varchar(120) NOT NULL,
  body text NOT NULL
);
```

```ts
// src/routes/notes.ts
import { z } from "zod";
import { pool } from "../db";

const createNoteSchema = z.object({
  title: z.string().trim().min(1),
  body: z.string().min(1),
});

export async function createNote(rawBody: unknown) {
  const input = createNoteSchema.parse(rawBody);
  return pool.query(
    "INSERT INTO notes (id, title, body) VALUES (gen_random_uuid(), $1, $2) RETURNING id",
    [input.title, input.body],
  );
}
```
