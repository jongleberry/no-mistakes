import { request, test } from "@playwright/test";

test("context-local", async () => {
  const api = await request.newContext({ baseURL: "http://localhost:3000/api/" });
  const client = api;
  await client.get("items/1");
});
