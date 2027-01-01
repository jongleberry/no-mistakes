import { test } from "@playwright/test";

test("docs dynamic", async ({ request }) => {
  const name = process.env.DOC_NAME ?? "";
  await request.get(`/api/docs/${name}`);
});
