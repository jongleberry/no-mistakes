import express from "express";

const httpApp = express();
httpApp.get("/api/catalog", (_req, res) => res.json({ title: "Catalog" }));
