import express from "express";

const app = express();
app.all("/api/items", (req, res) => {
  const keep = req.query.keep;
  res.json({ keep });
});
app.post("/api/exact", (req, res) => {
  const ok = req.query.ok;
  res.json({ ok });
});
app.all("/api/exact", (_req, res) => {
  res.json({});
});
