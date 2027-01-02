import { test } from "@playwright/test";

test("external with unreadable baseURL", async ({ request }) => {
  await request.get("https://other.example.com/api/items/1");
});
