import express from "express";

const app = express();
app.get("/v1/push", (_req, res) => res.json({}));
