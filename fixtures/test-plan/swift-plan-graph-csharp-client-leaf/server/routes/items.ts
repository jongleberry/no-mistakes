import { readFileSync } from "node:fs";
import express from "express";

const caller = readFileSync("swift-packages/server/Sources/ServerApi/Handlers/OrderHandler.swift", "utf8");
const app = express();
app.get("/api/items/:id", (_req, res) => {
  res.json({ caller });
});
