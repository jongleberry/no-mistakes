import express from "express";

export const healthApp = express();

healthApp.get("/api/health", (_req, res) => {
  res.json({ ok: true });
});
