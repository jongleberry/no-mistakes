import { readFileSync } from "node:fs";
import express from "express";

const caller = readFileSync("dotnet-caller/OrderCaller.cs", "utf8");
const app = express();
app.get("/api/items/:id", (_req, res) => {
  res.json({ caller });
});
