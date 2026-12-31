import { expect, test } from "@playwright/test";

test("gets item", async ({ request }) => {
  const res = await request.get("/api/items/1");
  expect(res.ok()).toBeTruthy();
});
