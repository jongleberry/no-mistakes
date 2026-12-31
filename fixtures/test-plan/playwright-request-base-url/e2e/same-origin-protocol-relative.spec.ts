import { test } from "@playwright/test";

test("same origin protocol relative", async ({ request }) => {
  await request.get("//localhost:3000/api/items/1");
});
