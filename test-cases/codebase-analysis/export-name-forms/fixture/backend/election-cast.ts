import express from "express";

const app = express();
app.get("/v1/election-cast", (_req, res) => res.json({}));
