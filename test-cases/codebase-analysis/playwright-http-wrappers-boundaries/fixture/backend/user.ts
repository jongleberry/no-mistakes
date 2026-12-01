import express from "express";

const app = express();

app.get("/api/users/:id", (_req, res) => res.json({ ok: true }));
