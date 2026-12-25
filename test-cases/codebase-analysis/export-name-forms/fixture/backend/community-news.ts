import express from "express";

const app = express();
app.get("/v1/community-news", (_req, res) => res.json({}));
