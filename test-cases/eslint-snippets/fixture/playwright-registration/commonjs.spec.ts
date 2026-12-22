const { test, expect: verify } = require("./fixture");

test("catalog commonjs preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
});

test("catalog commonjs complete", async ({ page }) => {
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
