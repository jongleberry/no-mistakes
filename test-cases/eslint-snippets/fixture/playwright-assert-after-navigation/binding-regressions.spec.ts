import { expect, test, type Page } from "@playwright/test";

const identity = <T>(value: T) => value;
const callback = identity(async ({ page }: { page: Page }) => {
  await page.goto("/registered");
});
test("reports a registration callback stored in a constant", callback);

test("reports a step callback stored in a constant", async ({ page }) => {
  const callback = identity(async () => {
    await page.goto("/step");
  });
  await test.step("navigate", callback);
});

test("tracks a known computed key", async ({ page }) => {
  const key = "page";
  async function open({ page }: { page: Page }) {
    await page.goto("/computed");
  }
  await open({ [key]: page });
});

test("does not guess a runtime computed key", async ({ page }) => {
  const key = process.env.KEY || "other";
  async function open({ page }: { page: Page }) {
    await page.goto("/unknown");
  }
  await open({ [key]: page } as { page: Page });
});

test("uses a missing property default", async ({ page }) => {
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/default");
  }
  await open({});
});

test("does not override a supplied property with its default", async ({ page, context }) => {
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/other");
  }
  const other = await context.newPage();
  await open({ destination: other });
  await expect(other).toHaveTitle("Other");
});
