import { test, type Page } from "browser-kit";

const row = (page: Page) => page.locator("input");
function other(page: FakePage) { return page.locator("input"); }
async function later(page: Page) { return page.locator("input"); }

test("opens", async ({ withPage, unknown, page }) => {
  await withPage(async other => other.keyboard.press("ControlOrMeta+Enter"));
  await unknown(async other => other.keyboard.press("Meta+Enter"));
  await row(page).press("ControlOrMeta+Enter");
  await other(fake).press("Meta+Enter");
  await later(page).press("Meta+Enter");
});
