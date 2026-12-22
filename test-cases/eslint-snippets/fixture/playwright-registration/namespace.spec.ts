import * as suite from "./fixture";

suite.test("catalog namespace preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await suite.expect(page).toHaveURL("/catalog");
});

suite.test("catalog namespace complete", async ({ page }) => {
  await page.goto("/catalog");
  await suite.expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
