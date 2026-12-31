import { expect, test } from "@playwright/test";

test("gets health", async ({ request }) => {
  const res = await request.get("/api/health");
  expect(res.ok()).toBeTruthy();
});
