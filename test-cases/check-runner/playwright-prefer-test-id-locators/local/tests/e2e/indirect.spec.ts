import { makeTest, test } from "./indirect";

const scenario = makeTest({});
scenario("publish with options", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

test("publish with wrapped callback", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
