import { request, test } from "@playwright/test";

test("context-assigned", async () => {
  let api;
  api = await request.newContext({ baseURL: "http://localhost:3000/api/" });
  await api.get("items/1");
});
