import express from "express";

const app = express();

app.post("/api/widgets", (_req, res) => {
  res.json({ ok: true });
});
