import express from "express";
import { alpha } from "../queues";
export const app = express();
app.post("/api/enqueue", async (_req, res) => {
  await alpha.add("http", {});
  res.json({ ok: true });
});
