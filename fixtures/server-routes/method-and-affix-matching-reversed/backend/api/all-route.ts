import express from "express";
import { Hono } from "hono";

const app = express();
app.all("/api/any", (_req, res) => {
  res.json({ ok: true });
});

const hono = new Hono();
hono.use("/api/use-any", async (c, next) => {
  await next();
});
export { app as allRoute, hono as useRoute };
