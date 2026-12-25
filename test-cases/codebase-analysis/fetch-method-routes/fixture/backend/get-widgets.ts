import express from "express";

const app = express();

app.get("/api/widgets", (_req, res) => {
  res.json([]);
});
