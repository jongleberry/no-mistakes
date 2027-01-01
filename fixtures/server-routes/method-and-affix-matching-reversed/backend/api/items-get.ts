import express from "express";

const app = express();
app.get("/api/items-read", (_req, res) => {
  res.json({ ok: true });
});
export { app as itemsGet };
