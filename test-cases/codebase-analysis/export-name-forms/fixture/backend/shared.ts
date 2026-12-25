import express from "express";

const app = express();
app.get("/v1/shared", (_req, res) => res.json({}));
