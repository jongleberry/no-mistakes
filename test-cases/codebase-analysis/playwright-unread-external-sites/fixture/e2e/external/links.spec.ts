import { expect, test } from "@playwright/test";

test("links to other sites", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL("https://docs.example.com/");
  await page.goto("/login");
  await page.waitForURL("https://id.example.org/login");
  await page.goto("/terms");
  await page.waitForURL("https://pay.example.net/**");
  await page.goto("https://status.example.com/login");
});
