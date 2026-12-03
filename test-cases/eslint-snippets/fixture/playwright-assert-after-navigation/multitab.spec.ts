import { expect, test, type BrowserContext, type Page } from "@playwright/test";

async function openOrders(page: Page, context: BrowserContext) {
  const first = await context.newPage();
  const second = await context.newPage();
  const third = await context.newPage();
  const fourth = await context.newPage();
  const fifth = await context.newPage();
  if (process.env.FIRST) await first.getByRole("link").click();
  if (process.env.SECOND) await second.getByRole("link").click();
  if (process.env.THIRD) await third.getByRole("link").click();
  if (process.env.FOURTH) await fourth.getByRole("link").click();
  if (process.env.FIFTH) await fifth.getByRole("link").click();
  if (process.env.USE_LINK) await page.getByRole("link").click();
  else await page.goto("/orders");
  if (process.env.EXTRA) await page.title();
}

test("reports navigation after the branch limit", async ({ page, context }) => {
  await openOrders(page, context);
});

test("accepts an assertion after the branch limit", async ({ page, context }) => {
  await openOrders(page, context);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});
