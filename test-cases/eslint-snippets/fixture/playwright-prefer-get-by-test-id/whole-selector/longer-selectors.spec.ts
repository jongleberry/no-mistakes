import { expect, test } from "@playwright/test";

test("selects more than one test id", async ({ page }) => {
  const list = page.getByTestId("list");
  await page.locator('[data-testid="list"] li').first().click();
  await page.locator('ul[data-testid="list"]').click();
  await page.locator('[data-testid="row"].selected').click();
  await page.locator('[data-testid="row"]:visible').click();
  await page.locator('[data-testid="row"]:has-text("Ada")').click();
  await page.locator('[data-testid="row"]:nth-child(2)').click();
  await page.locator('li:not([data-testid="row"])').click();
  await page.locator('section:has([data-testid="row"])').click();
  await page.locator('[data-testid="label"] + input').fill("Ada");
  await page.locator('[data-testid="label"] ~ input').fill("Ada");
  await page.locator('[data-testid="list"] >> text=Ada').click();
  await page.locator('[data-testid="list"] >> nth=0').click();
  await page.locator('[data-testid="form"] [data-testid="name"]').fill("Ada");
  await page.locator('[data-testid="dialog"] [data-pw="close"]').click();
  await page.waitForSelector('[data-testid="form"] input');
  await page.click('[data-testid="form"] button');
  await page.dragAndDrop('[data-testid="card"] .handle', '[data-testid="column"] > ul');
  await list.locator('[data-testid^="row-"]').first().click();
  await expect(list).toBeVisible();
});
