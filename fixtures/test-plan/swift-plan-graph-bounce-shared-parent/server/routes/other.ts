import express from "express";

const app = express();
app.get("/api/other/:id", (_req, res) => {
  res.json({ ok: true });
});
