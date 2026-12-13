import { expect, test } from "@playwright/test";

async function assertMenuOpen(page: any) {
  await expect(page.getByRole("menu")).toBeVisible();
}

test.describe("enclosing describe hook", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByRole("menu")).toBeVisible();
  });

  test("direct child test inherits enclosing beforeEach", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });

  test.describe("nested child suite", () => {
    test("nested test inherits outer describe beforeEach", async ({ page }) => {
      await expect(page.getByRole("button", { name: "Archive" })).toBeHidden();
    });
  });
});

test.describe("enclosing describe hook with helper and multiple hooks", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/2");
  });

  test.beforeEach(async ({ page }) => {
    await assertMenuOpen(page);
  });

  test("second beforeEach proves menu rendered", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Lock" })).toHaveCount(0);
  });
});
