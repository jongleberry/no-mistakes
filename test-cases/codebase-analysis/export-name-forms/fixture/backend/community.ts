import express from "express";

const app = express();
app.get("/v1/community", (_req, res) => res.json({}));
