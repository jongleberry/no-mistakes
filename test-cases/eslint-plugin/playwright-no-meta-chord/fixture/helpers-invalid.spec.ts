import { test, type Page, type Locator as Target } from "browser-kit";

function row(page: Page, id: string) {
  return page.locator(id);
}

test("opens", async ({ withPage: open, page }) => {
  await open(async other => {
    await other.keyboard.press("Meta+Enter");
  });
  const item = row(page, "entry");
  await item.getByTestId("save").press("Shift+Meta+Enter", { delay: 5 });
  const target: Target = select();
  await target.press("Meta+Enter");
});
