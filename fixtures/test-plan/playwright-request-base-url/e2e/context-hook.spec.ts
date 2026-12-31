import { test, type APIRequestContext } from "@playwright/test";

let api: APIRequestContext;
test.beforeAll(async ({ playwright }) => {
  api = await playwright.request.newContext({ baseURL: "http://localhost:3000/api/" });
});
test("hook", async () => {
  await api.get("items/1");
});
