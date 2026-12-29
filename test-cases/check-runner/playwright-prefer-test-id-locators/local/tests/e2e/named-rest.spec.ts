import { restTest as run, ordinary as step } from "./named-wrappers";

run.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

run("publish via rest", async ({ page }) => {
  await page.goto("/");
  await step("ordinary helper", async () => {
    await page.getByText("Publish entry").click();
  });
});
