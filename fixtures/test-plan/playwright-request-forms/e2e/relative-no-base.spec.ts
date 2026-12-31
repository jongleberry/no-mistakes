import { test } from "@playwright/test";

test("relative without baseURL", async ({ request }) => {
  await request.get("api/items/1");
});
