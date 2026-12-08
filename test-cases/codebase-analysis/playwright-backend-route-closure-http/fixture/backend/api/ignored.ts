import express from "express";

const httpApp = express();
httpApp.get("/api/ignored", (_req, res) => res.json({ ok: true }));
