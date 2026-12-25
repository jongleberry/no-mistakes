import express from "express";

const app = express();

app.get("/api/widgets", (req, res) => {
  const filter = req.query.filter;
  res.json({ filter });
});
