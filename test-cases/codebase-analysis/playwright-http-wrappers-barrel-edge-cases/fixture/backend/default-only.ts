import express from "express";

const app = express();
app.get("/v1/default-only", (_req, res) => res.json([]));
