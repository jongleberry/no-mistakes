import { test, type Page } from "@playwright/test";

async function submit(page: Page) {
  await page.keyboard.press("Meta+Enter");
  const input = page.getByRole("textbox");
  await input.press("Meta+Enter");
}

test("fixture page", async ({ page, browser }) => {
  await page.keyboard.press("Meta+Enter");
  const other = await (await browser.newContext()).newPage();
  await other.keyboard.press("Meta+Enter");
  await submit(page);
});
