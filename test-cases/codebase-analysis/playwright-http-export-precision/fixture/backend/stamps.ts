import express from "express";

const app = express();
app.get("/v1/stamps", (_req, res) => res.json({}));
