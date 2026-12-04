import { test, type Page } from "@playwright/test";

test("tracks an explicit page after a spread", async ({ page }) => {
  async function open({ page }: { page: Page }) {
    await page.goto("/orders");
  }
  await open({ ...getOptions(), page });
});

test("does not track a page overwritten by a spread", async ({ page }) => {
  async function open({ page }: { page: Page }) {
    await page.goto("/other");
  }
  await open({ page, ...getOptions() });
});

declare function getOptions(): { page?: Page };
