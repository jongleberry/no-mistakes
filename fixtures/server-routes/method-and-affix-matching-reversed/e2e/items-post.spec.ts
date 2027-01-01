import { test } from "@playwright/test";

test("post items", async ({ request }) => {
  await request.post("/api/items");
});
