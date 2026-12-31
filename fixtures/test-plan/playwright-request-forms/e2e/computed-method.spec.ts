import { test } from "@playwright/test";

test("computed method", async ({ request }) => {
  const method = process.env.METHOD!;
  await request[method]("/api/items/1");
  await request[method](process.env.API_PATH!);
});
