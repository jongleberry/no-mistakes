import { test } from "@playwright/test";

test("docs md", async ({ request }) => {
  await request.get("/api/docs/ann.md");
});
