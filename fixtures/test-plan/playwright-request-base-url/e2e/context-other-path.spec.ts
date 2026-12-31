import { request, test } from "@playwright/test";

test("context-other-path", async () => {
  const api = await request.newContext({ baseURL: "http://localhost:3000/v2/" });
  await api.get("api/items/1");
});
