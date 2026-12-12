import { expect, test } from "@playwright/test";

test("locator receivers", async ({ page }) => {
  void page.filter({ visible: true });
  void page.getByText("Preview").filter({ visible: true }).describe("preview");
});

test("locator assertion with a capped timeout", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading").describe("heading")).toBeVisible({ timeout: 20000 });
});

test("accessible name with a capped timeout", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading")).toHaveAccessibleName("Preview", { timeout: 20000 });
});

test("locator matcher timeout boundaries", async ({ page }) => {
  const field = page.getByRole("textbox");
  await expect(field).toContainClass("active", { timeout: 20000 });
  await expect(field).toHaveAccessibleDescription("Notes", { timeout: 20000 });
  await expect(field).toHaveAccessibleErrorMessage("Required", { timeout: 20000 });
  await expect(field).toMatchAriaSnapshot("- textbox", { timeout: 20000 });

  await expect(field).toHaveAccessibleName("Notes", { timeout: 5000 });
  await expect(field).toContainClass("active", { timeout: 5000 });
  await expect(field).toHaveAccessibleDescription("Notes", { timeout: 5000 });
  await expect(field).toHaveAccessibleErrorMessage("Required", { timeout: 5000 });
  await expect(field).toMatchAriaSnapshot({ name: "notes.aria.yml", timeout: 5000 });
});
