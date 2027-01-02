import { expect, test } from "@playwright/test";

function acquire() {
  return {};
}

test("immutable let alias chain is followed", async ({ page }) => {
  let next = page;
  let alias = next;
  await alias.goto("/");
  await expect(alias.locator("main")).toBeVisible();
  await alias.locator("button").click();
});

test("shadowed immutable let is followed", async ({ page }) => {
  let next = page;
  const shadow = () => {
    let next = 1;
    return next;
  };
  console.log(shadow());
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});

test("assignment after declaration stays incomplete", async ({ page }) => {
  let next = page;
  next = page;
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});

test("compound assignment after declaration stays incomplete", async ({ page }) => {
  let next = page;
  next ??= page;
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});

test("destructuring assignment after declaration stays incomplete", async ({ page }) => {
  let next = page;
  [next] = [page];
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});

test("update expression stays incomplete", async ({ page }) => {
  let count = 0;
  count++;
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("loop head write stays incomplete", async ({ page }) => {
  let next = page;
  for (next of [page]) {}
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});

test("write inside a nested function stays incomplete", async ({ page }) => {
  let count = 0;
  const nested = () => {
    count += 1;
  };
  console.log(nested);
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("using declaration stays incomplete", async ({ page }) => {
  using resource = acquire();
  console.log(resource);
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("await using declaration stays incomplete", async ({ page }) => {
  await using resource = acquire();
  console.log(resource);
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("immutable let alias navigations count toward the limit", async ({ page }) => {
  let next = page;
  await next.goto("/");
  await expect(next.locator("main")).toBeVisible();
  await next.reload();
  await expect(next.locator("main")).toBeVisible();
  await next.reload();
  await expect(next.locator("main")).toBeVisible();
  await next.locator("button").click();
});
