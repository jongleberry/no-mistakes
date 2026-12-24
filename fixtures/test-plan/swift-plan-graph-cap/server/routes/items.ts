import express from "express";

const app = express();
app.get("/api/items/:id", (_req, res) => {
  res.json({ ok: true });
});
