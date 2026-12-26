import express from "express";

const app = express();

app.get("/api/orders", (req, res) => {
  const { page } = req.query;
  res.json({ page });
});
