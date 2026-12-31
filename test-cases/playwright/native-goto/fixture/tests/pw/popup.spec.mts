import { test } from "@playwright/test";

test("popup", async ({ context }) => {
  const popup = await context.newPage();
  await popup.goto("/red");
});
