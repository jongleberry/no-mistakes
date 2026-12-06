import { expect, test } from "@playwright/test";

async function open(page) {
  await page.goto("/editor");
}

async function save(page) {
  await page.getByLabel("Name").fill("Ada");
  await page.getByRole("button", { name: "Save" }).click();
}

async function openFields({ page }) {
  await page.goto("/fields");
}

test("saves through a helper", async ({ page }) => {
  await open(page);
  await save(page);
  await expect(page.getByRole("status")).toHaveText("Saved");
});

test("clicks after a destructured helper", async ({ page }) => {
  await openFields({ page });
  await page.getByRole("button", { name: "Save" }).click();
});

test.describe("nested helper", () => {
  async function publish(page) {
    await page.getByRole("button", { name: "Publish" }).click();
  }

  test("publishes", async ({ page }) => {
    await page.goto("/draft");
    await publish(page);
  });
});

async function unused(page) {
  await page.goto("/unused");
}

test("does not call the unused helper", async ({ page }) => {
  await expect(page.getByRole("heading")).toBeVisible();
});
