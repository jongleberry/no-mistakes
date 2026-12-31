import { test } from "@playwright/test";

let api: { get: (u: string) => Promise<unknown> };

test.beforeAll(async ({ playwright }) => {
  api = await playwright.request.newContext();
});

test("lists orders via beforeAll context", async () => {
  await api.get("/api/orders");
});
