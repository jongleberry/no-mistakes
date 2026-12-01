import express from "express";

const app = express();

app.get("/api/native-only", (_req, res) => res.json({ ok: true }));
