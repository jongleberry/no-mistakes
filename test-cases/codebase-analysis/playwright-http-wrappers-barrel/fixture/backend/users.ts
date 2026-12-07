import express from "express";

const app = express();
app.get("/v1/users", (_req, res) => res.json([]));
