import { test } from "@playwright/test";

test("items", async ({ request }) => {
  await request.get("/api/items");
});
