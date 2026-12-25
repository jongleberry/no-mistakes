import express from "express";

const app = express();
app.get("/v1/election-clear", (_req, res) => res.json({}));
