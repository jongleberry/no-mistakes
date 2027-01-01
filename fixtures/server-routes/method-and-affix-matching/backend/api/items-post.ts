import express from "express";

const app = express();
app.post("/api/items", (_req, res) => {
  res.json({ ok: true });
});
export { app as itemsPost };
