import express from "express";

const app = express();

app.get("/api/team/:version?/profiles/:id?", (req, res) => {
  res.json({ limit: req.query.limit });
});

app.get("/api/users/:id?", (_req, res) => {
  res.json({ ok: true });
});
