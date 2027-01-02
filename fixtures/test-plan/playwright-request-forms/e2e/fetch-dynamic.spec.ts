import { test } from "@playwright/test";

test("dynamic fetch", async ({ request }) => {
  await request.fetch(process.env.API_PATH!);
});
