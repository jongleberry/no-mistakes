import { expect, test } from "@playwright/test";

async function assertMenuReady(page: any) {
  await expect(page.getByRole("menu")).toBeVisible();
}

const menuCheck = assertMenuReady;

test("preceding menu visibility proves menu opened", async ({ page }) => {
  await page.goto("/posts/1");
  const menu = page.getByRole("menu");
  await expect(menu).toBeVisible();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("spinner hidden plus positive text assertion", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByTestId("loading-spinner")).toBeHidden();
  await expect(page.getByText("Order #104")).toBeVisible();
});

test("positive count, double negation, and positive options", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("listitem")).toHaveCount(2);
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("negated absence assertions count as positive", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("listitem")).not.toHaveCount(0);
  await expect(page.getByRole("button", { name: "Delete" })).toBeHidden();
});

test("not.toBeHidden counts as positive", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("main")).not.toBeHidden();
  await expect(page.getByRole("button", { name: "Delete" })).toBeHidden();
});

test("toBeVisible with visible true and not.toBeAttached false count as positive", async ({
  page,
}) => {
  await page.goto("/orders");
  await expect(page.getByRole("main")).toBeVisible({ visible: true });
  await expect(page.getByRole("main")).not.toBeAttached({ attached: false });
  await expect(page.getByRole("button", { name: "Delete" })).not.toBeVisible();
});

test("toHaveURL alone without any absence check stays quiet", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
});

test("test with no assertions stays quiet", async ({ page }) => {
  await page.goto("/orders");
});

test("local helper performs positive assertion", async ({ page }) => {
  await page.goto("/posts/1");
  await menuCheck(page);
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("positive assertion inside test.step", async ({ page }) => {
  await page.goto("/posts/1");
  await test.step("verify list", async () => {
    await expect(page.getByRole("list")).toBeAttached();
  });
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("expect.poll counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect.poll(async () => page.title()).toBe("Posts");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("toHaveTitle counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page).toHaveTitle("Posts");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("toHaveScreenshot counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page).toHaveScreenshot("posts.png");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("toMatchAriaSnapshot counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("main")).toMatchAriaSnapshot("- main");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("toContainText and inline callback assertions count as positive", async ({ page }) => {
  const rows = ["first", "second"];
  await page.goto("/posts/1");
  await Promise.all(
    rows.map(async (label) => {
      await expect(page.getByText(label)).toContainText(label);
    }),
  );
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("named callback passed to map counts as positive", async ({ page }) => {
  const rows = ["first", "second"];
  const checkRow = async (label: string) => {
    await expect(page.getByText(label)).toBeVisible();
  };
  await page.goto("/posts/1");
  await Promise.all(rows.map(checkRow));
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("local object method counts as positive", async ({ page }) => {
  const menuActions = {
    async assertOpen() {
      await expect(page.getByRole("menu")).toBeVisible();
    },
  };
  await page.goto("/posts/1");
  await menuActions.assertOpen();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("toPass retry wrapper with positive assertion counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(async () => {
    await expect(page.getByRole("menu")).toBeVisible();
  }).toPass();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("skipped step absence check alone does not false-positive", async ({ page }) => {
  await page.goto("/posts/1");
  await test.step.skip("skipped absence check", async () => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });
});

test("object spread and non-matching option key are conservative", async ({ page }) => {
  const extra = { timeout: 1000 };
  await page.goto("/posts/1");
  await expect(page.getByRole("main")).toBeVisible({ timeout: 500 });
  await expect(page.getByRole("main")).toBeVisible({ visible: false, ...extra });
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("unrelated calls and dynamic matchers do not crash or false-positive", async ({ page }) => {
  const method = "toBeVisible";
  const box = { expect: (value: unknown) => ({ toHaveCount: (_n: number) => value }) };
  function fakeExpect(value: unknown) {
    return { toHaveCount: (_n: number) => value };
  }
  function fakeNs() {
    return box;
  }
  await page.goto("/posts/1");
  await page.keyboard.press("Escape");
  (expect(page.getByRole("main")) as any)[method]();
  box.expect(page.getByRole("button")).toHaveCount(0);
  (fakeNs as any).expect?.(page.getByRole("button")).toHaveCount(0);
  fakeExpect(page.getByRole("button")).toHaveCount(0);
  const dynamicFn = () => ({ toHaveCount: (_n: number) => undefined });
  dynamicFn().toHaveCount(0);
  await expect(page.getByRole("heading")).toHaveText("Posts");
});
