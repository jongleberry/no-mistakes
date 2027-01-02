import { test } from "./fixture";

test("missing", async ({ page }) => {
  const { exit } = await import("./actions");
  await exit(page);
});
