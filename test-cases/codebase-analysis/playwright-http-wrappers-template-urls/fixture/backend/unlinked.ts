import express from "express";

const app = express();
app.get("/v1/unlinked", (_req, res) => res.json({ ok: true }));
