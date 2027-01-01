import { test } from "./fixture";

test("computed", async ({ page }) => {
  const { enter } = await import(source);
  await enter(page);
});
