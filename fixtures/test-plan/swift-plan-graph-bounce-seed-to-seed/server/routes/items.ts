import express from "express";
import { readFileSync } from "node:fs";

const model = readFileSync(
  "swift-packages/isolated/Sources/IsoLib/ModelS.swift",
  "utf8",
);

const app = express();
app.get("/api/items/:id", (_req, res) => {
  res.json({ model });
});
