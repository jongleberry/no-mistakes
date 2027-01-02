import { test } from "@playwright/test";

test("localhost with unreadable baseURL", async ({ request }) => {
  await request.get("http://localhost:3000/api/items/1");
});
