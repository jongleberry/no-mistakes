import express from "express";

const app = express();

app.get("/dual", (req, res) => {
  res.json({ sort: req.query.sort });
});
