import { test } from "@playwright/test";

test("docs txt", async ({ request }) => {
  await request.get("/api/docs/ann.txt");
});
