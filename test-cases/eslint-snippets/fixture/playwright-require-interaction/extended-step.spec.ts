import { expect as baseExpect, test as base } from "@playwright/test";

const test = base.extend({});
const expect = baseExpect.extend({});

test("clicks inside an extended step", async ({ page }) => {
  await page.goto("/editor");
  await test.step("save", async () => {
    await page.getByRole("button", { name: "Save" }).click();
  });
});

test("clicks inside an extended poll", async ({ page }) => {
  await page.goto("/editor");
  await expect
    .poll(async () => {
      await page.getByRole("button", { name: "Save" }).click();
      return "Saved";
    })
    .toBe("Saved");
});
