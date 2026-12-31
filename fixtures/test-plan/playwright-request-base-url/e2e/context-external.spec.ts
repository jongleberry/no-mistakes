import { request, test } from "@playwright/test";

test("context-external", async () => {
  const api = await request.newContext({ baseURL: "https://outside.example/" });
  await api.get("api/items/1");
  await api.get("/api/items/1");
});
