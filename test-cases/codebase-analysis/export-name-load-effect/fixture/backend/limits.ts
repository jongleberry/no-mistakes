import express from "express";

const app = express();
app.get("/v1/limits", (_req, res) => res.json({}));
