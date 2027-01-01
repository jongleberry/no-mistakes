import { test } from "@playwright/test";

test("unrelated a", async ({ request }) => {
  await request.get("/other/a");
});
