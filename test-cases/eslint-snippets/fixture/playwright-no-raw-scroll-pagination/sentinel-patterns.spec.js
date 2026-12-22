import { test } from "@playwright/test";

const dynamicId = getDynamicId();

test("sentinel test id patterns and clean twins", async ({ page }) => {
  // Exact plain string match and clean twin
  await page.getByTestId("exact-sentinel").scrollIntoViewIfNeeded();
  await page.getByTestId("exact-sentinel-extra").scrollIntoViewIfNeeded();

  // Regex pattern /marker/ match and clean twin
  await page.getByTestId("x-marker").scrollIntoViewIfNeeded();
  await page.getByTestId("x-heading").scrollIntoViewIfNeeded();

  // Case-insensitive regex /^feed-.*-end$/i on attribute locator and clean twin
  await page.locator('[data-testid="Feed-Top-End"]').scrollIntoViewIfNeeded();
  await page.locator('[data-testid="feed-top-start"]').scrollIntoViewIfNeeded();

  // Global regex /repeat/g must reset lastIndex across repeated calls
  await page.getByTestId("repeat-1").scrollIntoViewIfNeeded();
  await page.getByTestId("repeat-2").scrollIntoViewIfNeeded();

  // Alias and refinement chain with regex pattern
  const alias = page.getByTestId("item-marker").last();
  await alias.scrollIntoViewIfNeeded();

  // Clean twins: dynamic argument and invalid regex entry fallback
  await page.getByTestId(dynamicId).scrollIntoViewIfNeeded();
  await page.getByTestId("invalid").scrollIntoViewIfNeeded();
});
