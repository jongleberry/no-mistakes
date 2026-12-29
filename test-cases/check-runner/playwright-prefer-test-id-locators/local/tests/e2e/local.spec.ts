import { mergeTests as combine, test as base } from "@playwright/test";

const it = base.extend({});
const scenario = combine(it, base);

it("publish draft", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

scenario("publish revision", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

function preview(it, page) {
  it("publish draft", async () => {
    await page.getByText("Publish entry").click();
  });
}
