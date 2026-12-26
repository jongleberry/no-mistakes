import express from "express";

const app = express();
app.get("/v1/sync", (_req, res) => res.json({}));
