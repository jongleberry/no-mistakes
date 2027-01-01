import { test } from "@playwright/test";

test("get items", async ({ request }) => {
  await request.get("/api/items");
});
