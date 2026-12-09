import express from "express";

const app = express();
app.get("/v1/chain", (_req, res) => res.json({}));
