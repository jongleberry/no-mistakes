import express from "express";

const app = express();
app.get("/v1/news", (_req, res) => res.json({}));
