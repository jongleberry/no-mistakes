import express from "express";

const httpApp = express();
httpApp.get("/api/health", (_req, res) => res.json({ ok: true }));
