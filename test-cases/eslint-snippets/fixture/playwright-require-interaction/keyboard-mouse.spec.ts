import { test } from "@playwright/test";

test("types with the keyboard", async ({ page }) => {
  await page.goto("/search");
  await page.keyboard.type("query");
});

test("presses through a keyboard alias", async ({ page }) => {
  const keyboard = page.keyboard;
  await page.goto("/search");
  await keyboard.press("Enter");
});

test("uses a computed keyboard", async ({ page }) => {
  await page.goto("/search");
  await page["keyboard"].press("Enter");
});

test("clicks with the mouse", async ({ page }) => {
  await page.goto("/canvas");
  await page.mouse.click(10, 20);
});

test("moves through a mouse alias", async ({ page }) => {
  const mouse = page.mouse;
  await page.goto("/canvas");
  await mouse.move(4, 5);
});

async function pressEnter(keyboard) {
  await keyboard.press("Enter");
}

test("presses through a keyboard helper", async ({ page }) => {
  await page.goto("/search");
  await pressEnter(page.keyboard);
});
