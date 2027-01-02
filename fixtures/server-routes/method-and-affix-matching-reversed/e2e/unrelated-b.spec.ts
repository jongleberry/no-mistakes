import { test } from "@playwright/test";

test("unrelated b", async ({ request }) => {
  await request.get("/other/b");
});
