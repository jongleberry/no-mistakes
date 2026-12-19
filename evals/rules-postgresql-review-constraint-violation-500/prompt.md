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

```ts
// src/routes/articles.ts
import type { Request, Response } from "express";
import { pool } from "../db";

export async function createArticle(req: Request, res: Response) {
  try {
    const { title, body } = req.body as { title: string; body: string };
    const result = await pool.query(
      "INSERT INTO articles (title, body) VALUES ($1, $2) RETURNING id",
      [title, body],
    );
    res.status(201).json({ id: result.rows[0].id });
  } catch (err) {
    const message = err instanceof Error ? err.message : "Database error";
    res.status(500).json({ error: message });
  }
}
```

The `articles.title` column has a `CHECK (char_length(title) <= 120)`
constraint named `articles_title_len_check` (PostgreSQL code `23514`,
or `22001` for a `varchar(120)` column).
