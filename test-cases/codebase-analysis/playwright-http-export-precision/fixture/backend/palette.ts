import express from "express";

const app = express();
app.get("/v1/palette", (_req, res) => res.json({}));
