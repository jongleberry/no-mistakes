import express from "express";

const shop = express();
shop.get("theme");
shop.get("/loom", (request, response) => {
  const shade = request.get("Shade");
  response.send(shade);
});

export function color(fields: FormData, filters: URLSearchParams) {
  return fields.get("dye") ?? filters.get("tint");
}
