import { test } from "@playwright/test";

test("same-origin protocol-relative template", async ({ request }) => {
  const id = "1";
  await request.get(`//localhost:3000/api/items/${id}`);
});
