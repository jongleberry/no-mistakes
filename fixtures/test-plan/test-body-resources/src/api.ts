import { readFileSync } from "node:fs";
import { app } from "./app";

function loadLegacyOrder() {
  return readFileSync("data/uncalled.json", "utf8");
}

app.get("/health", (_request, response) => {
  response.status(200).json({ ok: true });
});

app.get("/order", (_request, response) => {
  response.status(200).json(JSON.parse(readFileSync("data/route.json", "utf8")));
});
