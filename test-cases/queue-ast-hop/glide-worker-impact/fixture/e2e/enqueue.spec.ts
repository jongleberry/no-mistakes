import { expect, test } from "@playwright/test";
test("enqueues", async ({ request }) => {
  const res = await request.post("/api/enqueue");
  expect(res.ok()).toBeTruthy();
});
