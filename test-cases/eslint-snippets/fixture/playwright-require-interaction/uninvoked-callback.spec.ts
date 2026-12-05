import { expect, test } from "@playwright/test";

function remember(callback) {
  return callback;
}

test("uses the supplied callback instead of the default", async ({ page }) => {
  function act(cb = () => page.click("button")) {
    return cb();
  }
  await page.goto("/");
  await act(() => {});
  await expect(page).toHaveTitle("Home");
});

test("stores a click it never runs", async ({ page }) => {
  await page.goto("/");
  remember(() => page.getByRole("button", { name: "Save" }).click());
  await expect(page).toHaveTitle("Home");
});
