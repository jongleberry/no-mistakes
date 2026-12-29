import { customTest } from "./fixture";

const test = customTest.extend({});
const it = customTest.extend({});

test("publish with test", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

it("publish with it", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
