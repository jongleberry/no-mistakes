import { test } from "@playwright/test";

test("fetch relative", async ({ request }) => {
  await request.fetch("api/items/1");
});
