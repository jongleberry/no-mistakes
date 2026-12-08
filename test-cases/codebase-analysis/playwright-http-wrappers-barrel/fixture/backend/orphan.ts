import express from "express";

const app = express();
app.get("/v1/orphan", (_req, res) => res.json([]));
