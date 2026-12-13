import { expect, test } from "@playwright/test";
import * as pw from "@playwright/test";
import { navigateTo } from "./helpers";

const softExpect = expect.configure({ timeout: 2000 });
const extendedTest = test.extend({});

async function assertAbsent(page: any) {
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
}

test("only toHaveCount(0) after page.goto", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("only toBeHidden after navigation helper", async ({ page }) => {
  await navigateTo(page, "/posts/1");
  await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});

test("only not.toBeVisible and not.toBeAttached", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Lock" })).not.toBeVisible();
  await expect(page.getByRole("button", { name: "Pin" })).not.toBeAttached();
});

test("toHaveURL does not count as a positive UI assertion", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page).toHaveURL("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("explicit visible:false and attached:false options", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toBeVisible({ visible: false });
  await expect(page.getByRole("button", { name: "Archive" })).toBeAttached({ attached: false });
});

test("expect.soft and expect.configure absence checks", async ({ page }) => {
  await page.goto("/posts/1");
  await expect.soft(page.getByRole("button", { name: "Delete" })).toHaveCount(-0);
  await softExpect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});

test("absence inside test.step and local helper, with uncalled positive helper", async ({
  page,
}) => {
  const uncalled = async () => {
    await expect(page.getByRole("heading")).toBeVisible();
  };
  void uncalled;
  await test.step("check action", async () => {
    await assertAbsent(page);
  });
});

pw.test("namespace import test with absence check", async ({ page }) => {
  await page.goto("/posts/1");
  await pw.expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

extendedTest("extended test with absence check", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(+0);
});

test("toPass retry wrapper with only absence checks reports", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(async () => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  }).toPass();
});

test("skipped step positive check does not hide absence-only test", async ({ page }) => {
  await page.goto("/posts/1");
  await test.step.skip("skipped positive check", async () => {
    await expect(page.getByRole("menu")).toBeVisible();
  });
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("queued callback does not hide absence-only test", async ({ page }) => {
  const queue: Array<() => Promise<void>> = [];
  const checkMenu = async () => {
    await expect(page.getByRole("menu")).toBeVisible();
  };
  queue.push(checkMenu);
  queue.push(async () => {
    await expect(page.getByRole("heading")).toBeVisible();
  });
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("replaced local object method does not hide absence-only test", async ({ page }) => {
  const helpers = {
    async assertOpen() {
      await expect(page.getByRole("menu")).toBeVisible();
    },
  };
  helpers.assertOpen = async () => {};
  await page.goto("/posts/1");
  await helpers.assertOpen();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("cyclic member lookup terminates cleanly", async ({ page }) => {
  const selfRef: any = { run: null };
  const alias: any = { run: selfRef.run };
  const cyclic: any = { run: cyclic.run };
  await page.goto("/posts/1");
  alias.run?.();
  cyclic.run?.();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
