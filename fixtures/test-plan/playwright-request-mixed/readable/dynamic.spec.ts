import { test } from "@playwright/test";

test("dynamic URL", async ({ request }) => {
  await request.get(process.env.ITEM_URL);
});

test("external site", async ({ request }) => {
  await request.get("https://external.example/api/items");
});
