import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

test("shows the order", async ({ page }) => {
  const order = JSON.parse(readFileSync("data/shared.json", "utf8"));
  await expect(page.getByText(String(order.id))).toBeVisible();
});
