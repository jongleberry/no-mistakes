import express from "express";

const app = express();
app.get("/v1/catalog", (_req, res) => res.json([]));
