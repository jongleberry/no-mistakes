import express from "express";

const app = express();
app.get("/v1/billing", (_req, res) => res.json([]));
