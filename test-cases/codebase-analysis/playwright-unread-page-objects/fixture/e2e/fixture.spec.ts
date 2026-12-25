import { expect } from "@playwright/test";
import { test } from "./support/fixtures";

test("help", async ({ helpPage }) => {
  await expect(helpPage).toHaveTitle("Help");
});
