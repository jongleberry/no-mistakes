import express from "express";
import { result } from "./result";

const app = express();
app.get("/orders", (_, res) => res.json(result));
