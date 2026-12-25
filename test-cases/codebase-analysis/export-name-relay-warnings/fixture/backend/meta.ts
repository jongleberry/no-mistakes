import express from "express";

const app = express();
app.get("/v1/meta", (_req, res) => res.json({}));
