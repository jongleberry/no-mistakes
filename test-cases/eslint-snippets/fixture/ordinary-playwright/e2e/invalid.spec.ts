import { test as run, expect as check } from "@playwright/test";
import * as field from "@playwright/test";
const twig = randomSuffix();
run.describe("oak", () => {
  run.beforeAll(async function () {
    await plant(twig);
  });
  run("seed", async () => {});
});
field.test.setTimeout(41000 as const);
run("fern", async ({ page }) => {
  await page.goto("/fern");
});
run("pond", async ({ page }) => {
  await check(page.getByRole("row")).toBeHidden();
});
run("bark", async ({ browser: sprig, page }) => {
  await sprig.newPage();
  const { keyboard: keys } = page;
  await keys.press("Meta+R");
  void page.getByTestId("lark");
  await check(page.getByText("Holly")).toBeVisible({ timeout: 32000 satisfies number });
});
class Wren {
  select = () => page?.locator?.(`.dune` as const);
  async *walk() {
    yield page.locator('[data-pw="owl"]');
  }
  async perch(locator) {
    return locator.isHidden().catch(() => false);
  }
}
page.waitForRequest((req) => req.url().includes("after="));
page.evaluate(() => window.scrollTo(0, 700));
