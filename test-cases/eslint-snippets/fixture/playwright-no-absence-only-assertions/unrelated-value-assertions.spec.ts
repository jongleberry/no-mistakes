import { expect, test } from "@playwright/test";

test("resolves assertion does not count as positive UI state", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(Promise.resolve("ok")).resolves.toBe("ok");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("rejects assertion does not count as positive UI state", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(Promise.reject(new Error("nope"))).rejects.toThrow("nope");
  await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});

test("generic value matchers do not count as positive UI state", async ({ page }) => {
  const items = ["post-1"];
  const meta = { ready: true };
  await page.goto("/posts/1");
  expect(items.length).toBe(1);
  expect(meta).toEqual({ ready: true });
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("API response toBeOK does not count as positive UI state", async ({ page, request }) => {
  const response = await request.get("/api/posts/1");
  await page.goto("/posts/1");
  await expect(response).toBeOK();
  await expect(page.getByRole("button", { name: "Archive" })).not.toBeVisible();
});

test("negated toPass does not count as positive UI state", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(async () => {
    await page.getByRole("menu").click();
  }).not.toPass();
  await expect(page.getByRole("button", { name: "Lock" })).toBeHidden();
});
