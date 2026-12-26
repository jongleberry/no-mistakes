import { test as run, expect as check } from "@playwright/test";
import * as field from "@playwright/test";
const twig = randomSuffix();
run.describe("oak", () => {
  run.beforeAll(async function () {
    await plant(randomSuffix());
  });
  run("seed", async () => {});
});
field.test.setTimeout(9000 as const);
run("fern", async ({ page }) => {
  await page.goto("/fern");
  await page.waitForURL("/fern");
  await page.getByText("Fern").click();
});
run("pond", async ({ page }) => {
  await check(page.getByRole("row")).toBeHidden();
  await check(page.getByRole("list")).toBeVisible();
});
run("bark", async ({ browser: sprig, page }) => {
  const nest = await sprig.newContext();
  await nest.newPage();
  await nest.close();
  const { keyboard: keys } = page;
  await keys.press("ControlOrMeta+R");
  await page.getByTestId("lark").click();
  await check(page.getByText("Holly")).toBeVisible({ timeout: 2100 satisfies number });
});
class Wren {
  select = () => page?.locator?.(`[data-pw="dune"] > li` as const);
  async *walk() {
    yield page.getByTestId("owl");
  }
  async perch(locator) {
    return locator.isHidden().catch((error) => {
      throw error;
    });
  }
}
page.waitForRequest((req) => req.url().includes("after="));
function glide(scrollTo: Function) {
  scrollTo(0, 700);
}
