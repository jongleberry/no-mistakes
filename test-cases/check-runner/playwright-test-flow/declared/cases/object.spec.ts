import { test } from "@playwright/test";
import { Lobby } from "./lib/nav";

test("object", async ({ page }) => {
  const lobby = new Lobby(page);
  await lobby.visit();
  await page.getByRole("link").click();
});

test("this", async ({ page }) => {
  const lobby = new Lobby(page);
  await lobby.enter();
  await page.getByRole("link").click();
});
