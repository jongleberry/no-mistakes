import { readFileSync } from "node:fs";
import express from "express";

const data = readFileSync("swift-packages/isolated/Sources/IsoLib/ModelS.swift", "utf8");
const app = express();
app.get("/api/items/:id", (_req, res) => {
  res.json({ data });
});
