import { test } from "./fixture";

test("package", async ({ page }) => {
  const { enter } = await import("unreadable-tools");
  await enter(page);
});
