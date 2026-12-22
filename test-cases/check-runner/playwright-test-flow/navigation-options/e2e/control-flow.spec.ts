import { expect, test } from "./fixture";
import { OrdersPage } from "./orders-page";

declare const flag: boolean;
declare const hasMore: boolean;
declare const mode: string;
declare const routes: string[];
declare const labels: string[];
declare let cursor: number;

test("two branches with one navigation each stay within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } else {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("branches followed by another navigation exceed limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
  } else {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
  }
  await page.getByRole("button").click();
  await page.goto("/c");
  await expect(page.locator("h1")).toBeVisible();
});

test("early return branch plus fallback navigation stays within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
    return;
  }
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("for-of loop navigation exceeds limit", async ({ page }) => {
  await page.getByRole("button").click();
  for (const route of routes) {
    await page.goto("/step");
    await expect(page.locator("h1")).toBeVisible();
  }
});

test("while loop navigation exceeds limit", async ({ page }) => {
  await page.getByRole("button").click();
  while (hasMore) {
    await page.goto("/next");
    await expect(page.locator("h1")).toBeVisible();
  }
});

test("loop without navigation stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  for (const label of labels) {
    await page.getByRole("button").click();
  }
});

test("fixture operation in branch condition is incomplete", async ({ page }) => {
  if (page.url()) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("classic for loop and do-while and for-in loops exceed limit", async ({ page }) => {
  await page.getByRole("button").click();
  for (let i = 0; i < 3; i++) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
  }
  await page.goto("/after");
  await expect(page.locator("h1")).toBeVisible();
});

test("for-in and do-while loops exceed limit", async ({ page }) => {
  await page.getByRole("button").click();
  for (const key in routes) {
    await page.goto("/in");
    await expect(page.locator("h1")).toBeVisible();
  }
  do {
    await page.goto("/do");
    await expect(page.locator("h1")).toBeVisible();
  } while (hasMore);
});

test("single statement if and both branches returning stay within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
    return;
  } else {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
    return;
  }
});

test("single statement branch without braces stays within limit", async ({ page }) => {
  if (flag) await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("fixture operation in loop header is incomplete", async ({ page }) => {
  for (const ch of page.url()) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("fixture operation in classic for header is incomplete", async ({ page }) => {
  for (let current = page.url(); current.length > 0; current = "") {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("expression init for loop exceeds limit", async ({ page }) => {
  await page.getByRole("button").click();
  for (cursor = 0; cursor < 2; cursor++) {
    await page.goto("/expr-for");
    await expect(page.locator("h1")).toBeVisible();
  }
});

test("switch cases navigating once each stay within limit", async ({ page }) => {
  switch (mode) {
    case "a":
      await page.goto("/a");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      break;
    case "b":
      await page.goto("/b");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      break;
    default:
      await page.goto("/default");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      break;
  }
});

test("switch fallthrough exceeds limit", async ({ page }) => {
  switch (mode) {
    case "a":
      await page.goto("/a");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
    case "b":
      await page.goto("/b");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      break;
  }
});

test("switch returning in all cases stays within limit", async ({ page }) => {
  switch (mode) {
    case "a":
      await page.goto("/a");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      return;
    default:
      await page.goto("/b");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      return;
  }
});

test("switch header referencing fixture is incomplete", async ({ page }) => {
  switch (page.url()) {
    case "/a":
      await page.goto("/a");
      await expect(page.locator("h1")).toBeVisible();
      await page.getByRole("button").click();
      break;
  }
});

test("try with navigation and catch without navigation stays within limit", async ({ page }) => {
  try {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } catch {
    await page.getByRole("button").click();
  }
});

test("try without navigation and catch with navigation stays within limit", async ({ page }) => {
  try {
    await page.getByRole("button").click();
  } catch {
    await page.goto("/fallback");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("try and catch both navigating exceed limit", async ({ page }) => {
  try {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } catch {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("try with navigation and finally without navigation stays within limit", async ({ page }) => {
  try {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } finally {
    await page.getByRole("button").click();
  }
});

test("try without navigation and finally with navigation stays within limit", async ({ page }) => {
  try {
    await page.getByRole("button").click();
  } finally {
    await page.goto("/done");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("try and finally both navigating exceed limit", async ({ page }) => {
  try {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } finally {
    await page.goto("/cleanup");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("try early return plus finally navigation exceeds limit", async ({ page }) => {
  try {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
    return;
  } finally {
    await page.goto("/cleanup");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("navigation after early return is unreachable and stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  return;
  await page.goto("/unreachable");
});

test("else branch unchecked navigation merges pending state", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } else {
    await page.goto("/b");
    await page.getByRole("button").click();
  }
});

test("try conditional return plus finally navigation exceeds limit", async ({ page }) => {
  try {
    if (flag) {
      await page.goto("/a");
      return;
    }
  } finally {
    await page.goto("/done");
  }
});

test("try conditional return without nav plus finally nav stays within limit", async ({ page }) => {
  try {
    if (flag) {
      return;
    }
  } finally {
    await page.goto("/done");
  }
});

test("page object conditional return plus caller goto exceeds limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.openConditional();
  await page.goto("/b");
});

test("page object conditional return alone stays within limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.openConditional();
});

test("throw ends branch path like return and stays within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    throw new Error("stop");
  }
  await page.goto("/b");
});

test("throw inside try caught by navigating catch exceeds limit", async ({ page }) => {
  try {
    await page.goto("/a");
    throw new Error("stop");
  } catch {
    await page.goto("/b");
  }
});
