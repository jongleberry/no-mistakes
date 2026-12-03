import { expect, test, type Page } from "@playwright/test";

async function goToOrders(tab: Page) {
  await tab.goto("/orders");
}

async function checkOrders(tab: Page) {
  await test.step("check the orders page", async () => {
    await expect(tab.getByRole("heading")).toHaveText("Orders");
  });
}

test("navigates in a promise group", async ({ page }) => {
  await Promise.all([page.goto("/orders")]);
});

test("checks concurrently with navigation", async ({ page }) => {
  await Promise.all([page.goto("/orders"), expect(page.getByRole("heading")).toHaveText("Orders")]);
});

test("uses concurrent helpers that navigate and assert", async ({ page }) => {
  await Promise.all([goToOrders(page), checkOrders(page)]);
});

test("waits for a click-driven navigation", async ({ page }) => {
  await Promise.all([page.waitForURL("/orders"), page.getByRole("link").click()]);
});

test("asserts after the group finishes", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), page.waitForURL("/orders")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("checks an already settled navigation inside the group", async ({ page }) => {
  await page.goto("/orders");
  await Promise.all([expect(page.getByRole("heading")).toHaveText("Orders"), page.title()]);
});

test("checks two independently opened tabs", async ({ page, context }) => {
  const other = await context.newPage();
  await Promise.all([page.goto("/orders"), other.goto("/settings")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await expect(other.getByRole("heading")).toHaveText("Settings");
});

async function waitForOrders(page: Page) {
  await page.waitForURL("/orders");
}

test("waits for the click through a helper", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), waitForOrders(page)]);
});

test("waits for the click through a nested group", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), Promise.all([page.waitForURL("/orders")])]);
});

test("waits through a helper that also checks the destination", async ({ page }) => {
  async function waitAndCheck() {
    await page.waitForURL("/orders");
    await expect(page.getByRole("heading")).toHaveText("Orders");
  }
  await Promise.all([page.getByRole("link").click(), waitAndCheck()]);
});

test("waits for a URL with neither an action nor a navigation", async ({ page }) => {
  async function waitWithoutAction() {
    await page.waitForURL("/orders");
  }
  await Promise.all([waitWithoutAction(), page.title()]);
});

test("reaches a second page from the URL confirmation helper", async ({ page }) => {
  async function continueToSettings() {
    await page.waitForURL("/orders");
    await page.goto("/settings");
  }
  await Promise.all([page.getByRole("link").click(), continueToSettings()]);
  await expect(page.getByRole("heading")).toHaveText("Settings");
});

test("aborts while collecting destination details", async ({ page }) => {
  async function abortCollection() {
    throw new Error("Collection failed");
  }
  await page.goto("/orders");
  await Promise.all([page.title(), abortCollection()]);
});

test("checks sequentially awaited members inside a promise group", async ({ page }) => {
  await Promise.all([
    await page.goto("/orders"),
    await expect(page.getByRole("heading")).toBeVisible(),
  ]);
});

test("checks a promise assertion started after an awaited navigation", async ({ page }) => {
  await Promise.all([
    await page.goto("/orders"),
    expect(page.getByRole("heading")).toHaveText("Orders"),
  ]);
});

test("does not satisfy an unawaited navigation with an awaited sibling assertion", async ({
  page,
}) => {
  await Promise.all([page.goto("/orders"), await expect(page.getByRole("heading")).toBeVisible()]);
});

test("does not satisfy a later awaited navigation with an earlier unawaited assertion", async ({
  page,
}) => {
  await Promise.all([expect(page.getByRole("heading")).toBeVisible(), await page.goto("/orders")]);
});

test("checks sequentially awaited click, URL wait, and destination assertion", async ({ page }) => {
  await Promise.all([
    await page.getByRole("link").click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
  ]);
});

test("reports an awaited URL wait paired with an earlier concurrent click", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), await page.waitForURL("/orders")]);
});

test("mixes awaited navigation, unawaited read, and awaited destination assertion", async ({
  page,
}) => {
  await Promise.all([
    await page.goto("/orders"),
    page.title(),
    await expect(page.getByRole("heading")).toBeVisible(),
  ]);
});

test("confirms an earlier concurrent click and satisfies it with a later awaited assertion", async ({
  page,
}) => {
  await Promise.all([
    page.getByRole("link").click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
  ]);
});

test("keeps a post-wait awaited click active for a following URL wait", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    await page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await page.waitForURL("/settings");
});

test("waits concurrently for an already awaited click and checks the destination", async ({
  page,
}) => {
  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    page.waitForURL("/orders"),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("skips non-array Promise.all and handles prior actions and unconfirmed waits", async ({
  page,
}) => {
  async function waitThenGoto() {
    await page.waitForURL("/orders");
    await page.goto("/settings");
  }
  await Promise.all([waitThenGoto()]);
  await expect(page.getByRole("heading")).toHaveText("Settings");
  await page.getByRole("link").click();
  await Promise.all([page.getByRole("link").click(), page.title()]);
  const checks = [page.goto("/orders")];
  await Promise.all(checks);
});

test("pairs a promise-valued URL wait with a later explicitly awaited click", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Orders" }).click(),
  ]);
});

test("clears a promise-valued URL wait paired with a later awaited click when asserted", async ({
  page,
}) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Orders" }).click(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("does not confirm an earlier awaited URL wait with a later awaited click", async ({
  page,
}) => {
  await Promise.all([
    await page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Orders" }).click(),
  ]);
  await page.waitForURL("/next");
});

test("tracks conditional, repeated, and partially confirmed awaited actions in Promise.all", async ({
  page,
}) => {
  async function maybeClick() {
    if (process.env.CONDITIONAL) await page.getByRole("link").click();
  }
  await Promise.all([page.waitForURL("/orders"), await maybeClick()]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await Promise.all([await maybeClick(), await page.title(), page.waitForURL("/orders")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await Promise.all([
    await page.getByRole("link").click(),
    await page.getByRole("button").click(),
    await (async () => {
      if (process.env.CONFIRM) await page.waitForURL("/orders");
    })(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("does not count inherited actions for unrelated Promise.all members", async ({ page }) => {
  await page.getByRole("link", { name: "Orders" }).click();
  await Promise.all([
    Promise.resolve(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toBeVisible(),
    page.waitForURL("/orders"),
  ]);
});

test("advances sequential flow from awaited operands inside Promise.all members", async ({
  page,
}) => {
  let res;
  await Promise.all([
    Boolean(await page.goto("/orders")),
    await expect(page.getByRole("heading")).toBeVisible(),
  ]);
  await Promise.all([
    (res = await page.goto("/settings")),
    expect(page.getByRole("heading")).toBeVisible(),
  ]);
  await Promise.all([
    (await page.goto("/billing"), page.title()),
    await expect(page.getByRole("heading")).toBeVisible(),
  ]);
  void res;
});

test("reports unasserted awaited operand navigation inside Promise.all member", async ({
  page,
}) => {
  await Promise.all([Boolean(await page.goto("/orders")), page.title()]);
});

test("stops Promise.all evaluation when an awaited operand throws", async ({ page }) => {
  async function abort(): Promise<string> {
    throw new Error("stop");
  }
  await page.goto("/orders");
  await Promise.all([page.title(), Boolean(await abort())]);
});

test("stops Promise.all evaluation when a direct awaited member throws", async ({ page }) => {
  async function abort(): Promise<string> {
    throw new Error("stop");
  }
  await page.goto("/orders");
  await Promise.all([page.title(), await abort()]);
});

test("reports an action before a nested awaited URL wait without an assertion", async ({
  page,
}) => {
  await Promise.all([
    page.getByRole("link").click(),
    Promise.resolve(await page.waitForURL("/orders")),
  ]);
});

test("accepts an assertion after an action and nested awaited URL wait", async ({ page }) => {
  await Promise.all([
    page.getByRole("link").click(),
    Promise.resolve(await page.waitForURL("/orders")),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
});

test("does not pair a completed nested URL wait with a later action", async ({ page }) => {
  await Promise.all([
    Promise.resolve(await page.waitForURL("/orders")),
    page.getByRole("link").click(),
  ]);
});

test("requires the earlier destination before the next parallel navigation", async ({ page }) => {
  await page.goto("/start");
  await Promise.all([
    page.waitForURL("/orders"),
    page.getByRole("link", { name: "Orders" }).click(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("allows assertions on both destinations around the parallel navigation", async ({ page }) => {
  await page.goto("/start");
  await expect(page.getByRole("heading")).toHaveText("Start");
  await Promise.all([
    page.waitForURL("/orders"),
    page.getByRole("link", { name: "Orders" }).click(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("keeps a later promise-valued click active after an earlier confirmation", async ({
  page,
}) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await page.waitForURL("/settings");
});

test("keeps a promise-valued click after a wait consumes an awaited click", async ({ page }) => {
  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    page.waitForURL("/orders"),
    page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/settings");
});

test("keeps a promise-valued click before a wait consumes an awaited click", async ({ page }) => {
  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    page.getByRole("link", { name: "Settings" }).click(),
    page.waitForURL("/orders"),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/settings");
});

test("keeps a later click when a leading promise-valued wait consumes the first click", async ({
  page,
}) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Orders" }).click(),
    page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/settings");
});

test("keeps an awaited click after a promise-valued wait consumes the first click", async ({
  page,
}) => {
  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/settings");
});

test("a conditional wait can leave the awaited click available for a later wait", async ({
  page,
}) => {
  async function maybeWaitForOrders() {
    if (process.env.CONFIRM) await page.waitForURL("/orders");
  }

  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    maybeWaitForOrders(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/orders");
});

test("a conditional wait cannot revive an awaited click already consumed by a wait", async ({
  page,
}) => {
  async function maybeWaitForOrders() {
    if (process.env.CONFIRM) await page.waitForURL("/orders");
  }

  await Promise.all([
    await page.getByRole("link", { name: "Orders" }).click(),
    page.waitForURL("/orders"),
    maybeWaitForOrders(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/orders");
});
