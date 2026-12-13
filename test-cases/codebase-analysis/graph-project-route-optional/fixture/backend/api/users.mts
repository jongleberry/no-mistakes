import express from "express";

const app = express();

app.get("/api/users/:id?", (_req, res) => {
  res.json({ ok: true });
});

app.get("/files/:path*", (_req, res) => {
  res.json({ ok: true });
});
