import { test } from "@playwright/test";

test("same origin absolute", async ({ request }) => {
  await request.get("http://localhost:3000/api/items/1");
});
