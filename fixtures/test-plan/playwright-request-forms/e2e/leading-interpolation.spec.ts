import { test } from "@playwright/test";

test("leading interpolation", async ({ request }) => {
  await request.get(`${process.env.API_URL}/api/items/1`);
});
