import { test } from "./fixture";

declare const flag: boolean;
declare const hasMore: boolean;
declare const items: string[];

test("for loop always navigates and returns stays within limit", async ({ page }) => {
  for (let i = 0; i < 3; i++) {
    await page.goto("/a");
    return;
  }
});

test("for loop conditional navigate and return stays within limit", async ({ page }) => {
  for (let i = 0; i < 3; i++) {
    if (flag) {
      await page.goto("/a");
      return;
    }
  }
});

test("for loop conditional navigate and throw stays within limit", async ({ page }) => {
  for (let i = 0; i < 3; i++) {
    if (flag) {
      await page.goto("/a");
      throw new Error("stop");
    }
  }
});

test("for loop returning branch plus continuing nav exceeds limit", async ({ page }) => {
  for (let i = 0; i < 3; i++) {
    if (flag) {
      await page.goto("/a");
      return;
    }
    await page.goto("/b");
  }
});

test("for-of loop always navigates and returns stays within limit", async ({ page }) => {
  for (const item of items) {
    await page.goto("/a");
    return;
  }
});

test("for-of loop conditional navigate and return stays within limit", async ({ page }) => {
  for (const item of items) {
    if (flag) {
      await page.goto("/a");
      return;
    }
  }
});

test("for-of loop conditional navigate and throw stays within limit", async ({ page }) => {
  for (const item of items) {
    if (flag) {
      await page.goto("/a");
      throw new Error("stop");
    }
  }
});

test("for-of loop returning branch plus continuing nav exceeds limit", async ({ page }) => {
  for (const item of items) {
    if (flag) {
      await page.goto("/a");
      return;
    }
    await page.goto("/b");
  }
});

test("while loop always navigates and returns stays within limit", async ({ page }) => {
  while (hasMore) {
    await page.goto("/a");
    return;
  }
});

test("while loop conditional navigate and return stays within limit", async ({ page }) => {
  while (hasMore) {
    if (flag) {
      await page.goto("/a");
      return;
    }
  }
});

test("while loop conditional navigate and throw stays within limit", async ({ page }) => {
  while (hasMore) {
    if (flag) {
      await page.goto("/a");
      throw new Error("stop");
    }
  }
});

test("while loop returning branch plus continuing nav exceeds limit", async ({ page }) => {
  while (hasMore) {
    if (flag) {
      await page.goto("/a");
      return;
    }
    await page.goto("/b");
  }
});

test("do-while loop always navigates and returns stays within limit", async ({ page }) => {
  do {
    await page.goto("/a");
    return;
  } while (hasMore);
});

test("do-while loop conditional navigate and return stays within limit", async ({ page }) => {
  do {
    if (flag) {
      await page.goto("/a");
      return;
    }
  } while (hasMore);
});

test("do-while loop conditional navigate and throw stays within limit", async ({ page }) => {
  do {
    if (flag) {
      await page.goto("/a");
      throw new Error("stop");
    }
  } while (hasMore);
});

test("do-while loop returning branch plus continuing nav exceeds limit", async ({ page }) => {
  do {
    if (flag) {
      await page.goto("/a");
      return;
    }
    await page.goto("/b");
  } while (hasMore);
});
