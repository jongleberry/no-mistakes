import express from "express";

const app = express();

app.get("/api/only-get", (_req, res) => {
  res.json([]);
});
