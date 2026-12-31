import { test } from "@playwright/test";

test("static fetch", async ({ request }) => {
  await request.fetch("/api/items/1", { method: "POST" });
});
