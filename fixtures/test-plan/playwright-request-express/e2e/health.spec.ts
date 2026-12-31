import { expect, test } from "@playwright/test";

test("checks health", async ({ request }) => {
  const res = await request.get("/api/health");
  expect(res.ok()).toBeTruthy();
});
