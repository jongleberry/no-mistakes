import express from "express";
import { sendWelcome } from "./queue";

const app = express();
app.get("/api/orders", (req, res) => res.json([]));
app.post("/api/users", async (req, res) => {
  if (!req.body.email) {
    return res.status(400).end();
  }
  await sendWelcome(req.body.email);
  res.status(201).end();
});
app.listen(3000);
