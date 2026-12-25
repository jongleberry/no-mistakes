import express from "express";

const app = express();
app.get("/v1/status", (_req, res) => res.json({}));
