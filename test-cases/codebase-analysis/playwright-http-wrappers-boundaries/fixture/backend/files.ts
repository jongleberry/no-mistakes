import express from "express";

const app = express();

app.get("/api/files/*", (_req, res) => res.json({ ok: true }));
