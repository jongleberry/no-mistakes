import { request, test } from "@playwright/test";

test("context-dynamic", async () => {
  const api = await request.newContext({ baseURL: process.env.API });
  await api.get("api/items/1");
});
