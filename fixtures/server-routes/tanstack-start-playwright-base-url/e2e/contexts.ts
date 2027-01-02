import { request } from "@playwright/test";

export async function checkContexts() {
  const local = await request.newContext({ baseURL: "http://localhost:3000/api/" });
  await local.get("prefixed");
  const external = await request.newContext({ baseURL: "https://outside.example/v1/" });
  await external.get("api/external");
  await external.get("/v1/api/external");
  const unknown = await request.newContext({ baseURL: process.env.API });
  await unknown.get("api/health");
}
