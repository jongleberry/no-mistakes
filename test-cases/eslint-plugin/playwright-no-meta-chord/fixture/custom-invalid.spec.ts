import { test, type Page } from "browser-kit";

test("configured module", async ({ browser }) => {
  const page = await browser.newPage();
  await page.keyboard.press("Meta+K");
});

export async function open(page: Page) {
  await page.keyboard.press("Meta+K");
}
