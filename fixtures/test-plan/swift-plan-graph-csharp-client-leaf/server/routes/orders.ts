import { readFileSync } from "node:fs";
import express from "express";

const handler = readFileSync("swift-packages/server/Sources/ServerApi/Handlers/OrderHandler.swift", "utf8");
const app = express();
app.get("/api/orders/:id", (_req, res) => {
  res.json({ handler });
});
