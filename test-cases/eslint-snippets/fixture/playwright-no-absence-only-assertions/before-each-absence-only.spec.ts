import { expect, test } from "@playwright/test";

test.describe("absence-only beforeEach", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByTestId("spinner")).toBeHidden();
  });

  test.skip(({ browserName }) => browserName === "webkit", "WebKit only");
  test.fixme(({ browserName }) => browserName === "firefox", "Firefox only");

  test("no assertions in body inherits enclosing beforeEach absence", async ({ page }) => {
    await page.getByRole("button", { name: "Refresh" }).click();
  });

  test("toHaveURL in body still inherits enclosing beforeEach absence", async ({ page }) => {
    await expect(page).toHaveURL("/posts/1");
  });

  test("body absence merges with enclosing beforeEach absence", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });

  test("positive UI assertion in body satisfies enclosing beforeEach absence", async ({ page }) => {
    await expect(page.getByRole("heading")).toBeVisible();
  });

  test.describe("nested positive beforeEach", () => {
    test.beforeEach(async ({ page }) => {
      await expect(page.getByRole("heading")).toBeVisible();
    });

    test("inner positive beforeEach satisfies outer absence beforeEach", async ({ page }) => {
      await page.getByRole("button", { name: "Refresh" }).click();
    });
  });

  test.describe("nested absence beforeEach", () => {
    test.beforeEach(async ({ page }) => {
      await expect(page.getByRole("button", { name: "Delete" })).not.toBeAttached();
    });

    test("merges nested and outer beforeEach absences", async ({ page }) => {
      await expect(page).toHaveURL("/posts/1");
    });
  });
});

test.describe("sibling without beforeEach", () => {
  test("sibling test with no assertions stays quiet", async ({ page }) => {
    await page.goto("/posts/1");
  });
});

test.describe("outer positive beforeEach with inner absence beforeEach", () => {
  test.beforeEach(async ({ page }) => {
    await expect(page.getByRole("main")).toBeVisible();
  });

  test.describe("inner absence hook", () => {
    test.beforeEach(async ({ page }) => {
      await expect(page.getByTestId("spinner")).toBeHidden();
    });

    test("outer positive beforeEach satisfies inner absence hook", async ({ page }) => {
      await page.goto("/posts/1");
    });
  });
});

test.describe("same-scope absence and positive beforeEach hooks", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByTestId("spinner")).toBeHidden();
  });

  test.beforeEach(async ({ page }) => {
    await expect(page.getByRole("heading")).toBeVisible();
  });

  test("second beforeEach in same scope satisfies first absence hook", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });
});
