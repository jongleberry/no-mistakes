import express from "express";

const app = express();
app.get("/v1/live", (_req, res) => res.json({}));
