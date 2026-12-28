import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("possible string destinations", async ({ page }) => {
  await navigateTo(page, process.env.D, "/profile");
  await navigateTo(page, user.id, "/profile");
  await navigateTo(page, await lookup(), "/profile");
  await navigateTo(makePage(), "/profile");
  await navigateTo(page, page.url(), "/profile");
  await navigateTo(page, user.locator("a"), "/profile");
  await navigateTo(page, page.getByRole("link").getAttribute("href"), "/profile");
  await navigateTo(page, condition ? page.locator("a") : lookup(), "/profile");
});
