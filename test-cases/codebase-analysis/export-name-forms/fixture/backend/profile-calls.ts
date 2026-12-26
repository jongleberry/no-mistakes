import express from "express";

const app = express();
app.get("/v1/profile-calls", (_req, res) => res.json({}));
