import { test } from "./fixture";

test("ambiguous", async ({ page }) => {
  const { enter } = await import("./ambiguous");
  await enter(page);
});
