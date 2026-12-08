import express from "express";

const app = express();
app.get("/v1/boot", (_req, res) => res.json([]));
