import { test } from "@playwright/test";

test("baseURL fixture", async ({ request, baseURL }) => {
  await request.get(`${baseURL}/api/items/1`);
});
