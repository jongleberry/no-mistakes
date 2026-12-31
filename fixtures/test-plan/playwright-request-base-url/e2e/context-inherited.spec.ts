import { request, test } from "@playwright/test";

test("context-inherited", async () => {
  const api = await request.newContext();
  await api.get("api/items/1");
});
