import { test } from "@playwright/test";

test("relative with unreadable baseURL", async ({ request }) => {
  await request.get("api/items/1");
});
