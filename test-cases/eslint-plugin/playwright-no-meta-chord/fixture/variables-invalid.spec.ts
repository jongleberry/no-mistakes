import { test, type Page as BrowserPage } from "@playwright/test";

let shared: BrowserPage;
let assigned: BrowserPage;

test.beforeAll(async ({ browser }) => {
  assigned = await browser.newPage();
  await assigned.keyboard.press("Meta+S");
});

test("typed variables and new pages", async ({ browser, context }) => {
  await shared.press("#editor", "Meta+S");
  const local: BrowserPage = makePage();
  const { keyboard } = local;
  await keyboard.press("Meta+S");
  await (await context.newPage()).keyboard.press("Meta+S");
  await (await (await browser.newContext()).newPage()).locator("input").press("Meta+S");
  const owner = await browser.newContext();
  const popup = await owner.newPage();
  await popup.keyboard.press("Meta+S");
  const { keyboard: direct } = await browser.newPage();
  await direct.press("Meta+S");
});
