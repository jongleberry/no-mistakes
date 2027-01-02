import express from "express";

const app = express();
app.get("/api/multi", (_req, res) => {
  res.json({ ok: true });
});
app.post("/api/multi", (_req, res) => {
  res.json({ ok: true });
});
export { app as multiMethod };
