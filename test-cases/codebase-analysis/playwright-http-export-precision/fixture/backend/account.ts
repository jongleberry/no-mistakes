import express from "express";

const app = express();
app.get("/v1/account", (_req, res) => res.json({}));
