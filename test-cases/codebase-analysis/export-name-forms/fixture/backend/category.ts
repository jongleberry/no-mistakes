import express from "express";

const app = express();
app.get("/v1/category", (_req, res) => res.json({}));
