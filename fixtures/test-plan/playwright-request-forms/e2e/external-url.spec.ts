import { test } from "@playwright/test";

test("external urls stay silent", async ({ request }) => {
  await request.get("https://other.example.com/api/items/1");
  await request.get("//cdn.example.com/api/items/1");
});
