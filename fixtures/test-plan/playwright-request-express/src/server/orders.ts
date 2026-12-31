import express from "express";

export const ordersApp = express();

ordersApp.get("/api/orders/:id", (_req, res) => {
  res.json({ id: "1" });
});

ordersApp.post("/api/orders", (_req, res) => {
  res.status(201).json({ ok: true });
});
