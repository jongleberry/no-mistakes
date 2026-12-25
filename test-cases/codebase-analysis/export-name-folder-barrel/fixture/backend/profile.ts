import express from "express";

const app = express();
app.get("/v1/profile", (_req, res) => res.json({}));
