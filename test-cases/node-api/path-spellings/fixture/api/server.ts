import express from "express";
import { send } from "./queue";

const app = express();

app.get("/api/orders", (_request, response) => response.json([]));
app.post("/api/users", async (_request, response) => response.json(await send()));
