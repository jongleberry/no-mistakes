import express from "express";
import { catalogTitle } from "./service";

const app = express();

app.get("/api/catalog", (_req, res) => res.json(catalogTitle()));
