import { expect, test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-no-absence-only-assertions -- verified in beforeEach
test("suppressed next line", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("suppressed same line", async ({ page }) => { // no-mistakes-disable-line playwright-no-absence-only-assertions -- verified externally
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});
