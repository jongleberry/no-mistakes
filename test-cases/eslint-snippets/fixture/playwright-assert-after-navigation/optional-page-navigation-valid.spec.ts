import { expect, test, type Page } from "@playwright/test";

test("accepts optional navigation on the built-in page fixture with an assertion", async ({
  page,
}) => {
  await page?.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
});

async function openMaybePage(maybePage?: Page) {
  await maybePage?.goto("/orders");
}

test("preserves conditional behavior when a same-file helper can receive a missing page", async () => {
  await openMaybePage(undefined);
});

test("leaves optional navigation through a same-file helper outside direct-flow checks", async ({
  page,
}) => {
  await openMaybePage(page);
});

test("skips optional call on the goto method itself", async ({ page }) => {
  await page.goto?.("/orders");
});
