import { test as run, expect as verify } from "./fixture";

run("catalog renamed preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
});

run("catalog renamed complete", async ({ page }) => {
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
