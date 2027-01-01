import express from "express";
import { items } from "../lib/catalog";

const app = express();

app.get("/api/items", () => items);
