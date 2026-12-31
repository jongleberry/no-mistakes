import { test } from "@playwright/test";

test("relative with baseURL", async ({ request }) => {
  await request.get("api/items/1");
});
