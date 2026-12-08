import express from "express";

const app = express();
app.get("/v1/users/:id", (_req, res) => res.json({ ok: true }));
