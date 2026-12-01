import express from "express";

const app = express();

app.post("/api/catalog", (_req, res) => res.sendStatus(204));
