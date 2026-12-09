import express from "express";

const app = express();
app.get("/v1/totals", (_req, res) => res.json({}));
