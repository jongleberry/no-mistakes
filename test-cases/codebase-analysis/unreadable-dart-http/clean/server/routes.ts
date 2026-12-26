import express from "express";

const app = express();
app.get("/api/orders", (_req, res) => {
  res.json([]);
});
