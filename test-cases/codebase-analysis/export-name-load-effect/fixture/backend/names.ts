import express from "express";

const app = express();
app.get("/v1/names", (_req, res) => res.json({}));
