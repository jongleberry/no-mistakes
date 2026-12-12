import { test } from "@playwright/test";

test("locator origins", async ({ page, browser }) => {
  const context = await browser.newContext();
  const other = await context.newPage();
  return {
    primary: page.getByText("Preview").filter({ visible: true }).describe("preview"),
    secondary: other.frameLocator("iframe").getByRole("heading"),
    invalid: page.describe("page"),
    action: page.getByText("Preview").click(),
  };
});
