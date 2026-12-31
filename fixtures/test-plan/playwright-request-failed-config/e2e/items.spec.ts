import { test } from "@playwright/test";

test("items", async ({ request }) => {
  await request.get("http://localhost:3000/api/items");
});
