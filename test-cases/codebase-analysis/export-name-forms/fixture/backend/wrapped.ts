import express from "express";

const app = express();
app.get("/v1/wrapped", (_req, res) => res.json({}));
