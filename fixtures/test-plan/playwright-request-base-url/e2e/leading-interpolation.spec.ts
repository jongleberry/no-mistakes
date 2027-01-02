import { test } from "@playwright/test";

test("leading interpolation with baseURL", async ({ request }) => {
  await request.get(`${process.env.API_URL}/api/items/1`);
});
