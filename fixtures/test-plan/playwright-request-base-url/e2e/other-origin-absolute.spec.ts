import { test } from "@playwright/test";

test("other origin absolute", async ({ request }) => {
  await request.get("https://other.example.com/api/items/1");
});
