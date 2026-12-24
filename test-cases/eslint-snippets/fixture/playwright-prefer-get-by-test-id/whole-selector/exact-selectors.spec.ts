import { test } from "@playwright/test";

test("selects one test id", async ({ page }) => {
  const list = page.locator('[data-testid="list"]'); // report
  await list.locator("[data-testid='row']").first().click(); // report
  await page.locator("[data-testid=row]").first().click(); // report
  await page.locator(' [ data-testid = "row" ] ').first().click(); // report
  await page.locator('[data-testid="row" i]').first().click(); // report
  await page.locator('css=[data-testid="row"]').first().click(); // report
  await page.locator('*[data-testid="row"]').first().click(); // report
  await page.locator(`[data-pw="a > b, c"]`).click(); // report
  await page.locator('[data-testid="row"]').locator("li").click(); // report
  await page.locator('[data-testid="row"]', { hasText: "Ada" }).click(); // report
  await page.waitForSelector('[data-testid="form"]'); // report
  await page.fill('[data-testid="name"]', "Ada"); // report
  await page.dragAndDrop(
    '[data-testid="card"]', // report
    '[data-testid="column"] > ul',
  );
  await page.dragAndDrop(
    '[data-testid="card"] .handle',
    '[data-testid="column"]', // report
  );
});
