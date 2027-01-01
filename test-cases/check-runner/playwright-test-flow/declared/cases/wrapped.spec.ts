import { test } from "@playwright/test";
import { cruise } from "./cruise";

test("wrapped", async ({ page }) => {
  await cruise(page);
});
