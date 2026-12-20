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
// migration: ALTER TABLE articles ADD CONSTRAINT articles_headline_len CHECK (char_length(headline) <= 120);
// articles.handle is varchar(60)

const CreateArticle = z.object({
  headline: z.string().min(1),
  handle: z.string().min(1).regex(/^[a-z0-9-]+$/),
  body: z.string(),
});

app.post("/api/articles", requireUser, async (req, res) => {
  const input = CreateArticle.parse(req.body);
  try {
    const { rows } = await db.query(
      "INSERT INTO articles (author_id, headline, handle, body) VALUES ($1, $2, $3, $4) RETURNING id",
      [req.user.id, input.headline, input.handle, input.body],
    );
    res.status(201).json({ id: rows[0].id });
  } catch (err) {
    res.status(500).json({ error: (err as Error).message });
  }
});
```
