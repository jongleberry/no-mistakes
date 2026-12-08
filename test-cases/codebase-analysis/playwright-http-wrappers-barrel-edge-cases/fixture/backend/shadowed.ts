import express from "express";

const app = express();
app.get("/v1/shadowed", (_req, res) => res.json([]));
