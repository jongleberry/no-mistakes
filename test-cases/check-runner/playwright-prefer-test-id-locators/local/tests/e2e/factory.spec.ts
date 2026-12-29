import { makeMiddleware, makeTest } from "./fixture";

const test = makeTest();
const it = makeTest();

test("publish with test", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

it("publish with it", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

const middleware = makeMiddleware();
middleware("publish with it", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
