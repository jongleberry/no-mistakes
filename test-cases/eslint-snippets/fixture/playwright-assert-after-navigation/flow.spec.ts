import * as pw from "@playwright/test";

pw.test("checks both paths", async (fixtures) => {
  const page = fixtures.page;
  await page.goto("/settings");
  if (process.env.MOBILE) {
    await pw.expect(page.getByRole("heading")).toBeVisible();
  } else {
    await pw.test.step("check desktop settings", async () => {
      await pw.expect(page.getByRole("heading")).toHaveText("Settings");
    });
  }
});

pw.test("misses the assertion on the early return", async ({ page }) => {
  await page.goto("/settings");
  if (process.env.MOBILE) return;
  await pw.expect(page.getByRole("heading")).toBeVisible();
});

pw.test("checks a different tab", async ({ page, context }) => {
  const other = await context.newPage();
  const response = await page.goto("/settings");
  pw.expect(response?.ok()).toBe(true);
  await pw.expect(other.getByRole("heading")).toBeVisible();
});

pw.test("starts an assertion without waiting for it", async ({ page }) => {
  await page.goto("/settings");
  pw.expect(page.getByRole("heading")).toBeVisible();
});

pw.test("returns the assertion promise", async ({ page }) => {
  await page.goto("/settings");
  const expect = pw.expect.configure({ timeout: 2000 });
  return expect(page.getByRole("heading")).toHaveText("Settings");
});

pw.test("calls an unrelated goto", async () => {
  const page = { goto: async () => {} };
  await page.goto();
});

pw.test.beforeEach(async ({ page }) => {
  await page.goto("/setup");
});

pw.test("checks a page opened in a fresh context", async ({ browser }) => {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("/settings");
  await pw.expect(page).toHaveTitle("Settings");
  await context.close();
});

pw.test("checks a screenshot after keyboard navigation", async ({ page }) => {
  await page.keyboard.press("Enter");
  await page.waitForURL("/settings");
  await pw.expect(page).toHaveScreenshot("settings.png");
});

pw.test("checks the URL after a direct navigation", async ({ page }) => {
  await page.goto("/settings");
  await pw.expect(page).not.toHaveURL("/login");
});

pw.test("checks a destination through an immediately invoked helper", async ({ page }) => {
  await page.goto("/settings");
  await (async (tab) => {
    await pw.expect(tab.getByRole("heading")).toHaveText("Settings");
  })(page);
});

pw.test("checks the path that can pass", async ({ page, browser }) => {
  await page.goto("/settings");
  if (browser.browserType().name() === "webkit") {
    throw new Error("Settings are unavailable in this browser");
  }
  await pw.expect(page).toHaveTitle("Settings");
});

pw.test("logs links without making an assertion", async ({ page }) => {
  await page.goto("/settings");
  for (const link of await page.getByRole("link").all()) {
    console.log(await link.textContent());
  }
});

pw.test("checks non-web-first expect matcher, optional chain, generator, and dead code", async ({
  page,
}) => {
  async function* gen() {
    await page.goto("/ignored");
  }
  await gen().next();
  await page?.goto("/optional");
  await page.goto("/orders");
  await pw.expect(page.getByRole("heading")).toBeDefined();
  if (process.env.ABORT) {
    throw new Error("stop");
    await page.goto("/unreachable");
  }
});

pw.test("confirms a conditional navigation action sequentially", async ({ page, context }) => {
  const p1 = await context.newPage();
  const p2 = await context.newPage();
  const p3 = await context.newPage();
  const p4 = await context.newPage();
  const p5 = await context.newPage();
  if (process.env.A) await p1.click("a");
  if (process.env.F) await page.getByRole("link").click();
  if (process.env.B) await p2.click("a");
  if (process.env.C) await p3.click("a");
  if (process.env.D) await p4.click("a");
  if (process.env.E) await p5.click("a");
  await page.waitForURL("/a");
  await pw.expect(page.getByRole("heading")).toBeVisible();
});

pw.test("reports navigation assigned to an existing variable without assertion", async ({
  page,
}) => {
  let response;
  response = await page.goto("/settings");
  void response;
});

pw.test("tracks assigned navigations, sequence expressions, and deferred waitForURL", async ({
  page,
}) => {
  let response;
  response = await page.goto("/orders");
  await pw.expect(page).toHaveURL("/orders");
  void response;

  let flag = 0;
  await ((flag = 1), page.goto("/settings"));
  await pw.expect(page.getByRole("heading")).toBeVisible();
  void flag;

  const take = async (_x: unknown) => {};
  let argRes;
  await take((argRes = await page.goto("/orders")));
  await pw.expect(page.getByRole("heading")).toBeVisible();
  void argRes;

  await take((flag, await page.goto("/settings")));
  await pw.expect(page.getByRole("heading")).toBeVisible();

  const nav = page.waitForURL("/orders");
  const navAlias = nav;
  await page.getByRole("link").click();
  await navAlias;
  await pw.expect(page.getByRole("heading")).toBeVisible();

  const optionalNav = page.waitForURL?.("/ignored");
  await optionalNav;
  const num = 1;
  await num;
  const titleCall = page.title();
  await titleCall;
  const navGoto = page.goto("/direct");
  await navGoto;
});

pw.test("reports deferred waitForURL without a destination assertion", async ({ page }) => {
  const nav = page.waitForURL("/orders");
  await page.getByRole("link").click();
  await nav;
});

pw.test("reports both awaited conditional destinations", async ({ page }) => {
  await (process.env.ORDERS ? page.goto("/orders") : page.goto("/settings"));
});

pw.test("accepts a web-first check on either awaited conditional destination", async ({ page }) => {
  await (process.env.ORDERS ? page.goto("/orders") : page.goto("/settings"));
  await pw.expect(page.getByRole("heading")).toBeVisible();
});

const identity = <T>(callback: T) => callback;

pw.test(
  "checks a callback passed through a same-file identity function",
  identity(async ({ page }) => {
    await page.goto("/orders");
  }),
);

pw.test(
  "accepts an asserted callback passed through a same-file identity function",
  identity(async ({ page }) => {
    await page.goto("/orders");
    await pw.expect(page.getByRole("heading")).toHaveText("Orders");
  }),
);

pw.test("reports navigation on the right of a logical expression", async ({ page }) => {
  process.env.ORDERS && (await page.goto("/orders"));
});

pw.test("reports navigation when a logical assignment skips its assertion", async ({ page }) => {
  await page.goto("/orders");
  let checked: unknown = process.env.CHECKED;
  checked ||= await pw.expect(page).toHaveTitle("Orders");
});

pw.test("reports navigation inside a short-circuit call argument", async ({ page }) => {
  console.log(process.env.ORDERS && (await page.goto("/orders")));
});

pw.test("reports navigation when a call argument skips its assertion", async ({ page }) => {
  await page.goto("/orders");
  let checked: unknown = process.env.CHECKED;
  console.log((checked ??= await pw.expect(page).toHaveTitle("Orders")));
});

pw.test("reports navigation inside an object argument", async ({ page }) => {
  console.log({ response: await page.goto("/orders") });
});

pw.test("evaluates computed keys and property values in order", async ({ page }) => {
  console.log({
    [String(await page.goto("/orders"))]: await pw.expect(page).toHaveTitle("Orders"),
    async openSettings() {
      await page.goto("/settings");
    },
  });
});

pw.test("evaluates spreads in object arguments", async ({ page }) => {
  console.log({ ...{ response: await page.goto("/orders") } });
});

pw.test("evaluates only the reachable side of a literal logical expression", async ({ page }) => {
  false && (await page.goto("/unreachable"));
  await page.goto("/orders");
  true && (await pw.expect(page).toHaveTitle("Orders"));
});

pw.test("reports navigation inside a computed property key", async ({ page }) => {
  console.log({ [String(await page.goto("/orders"))]: "orders" });
});

pw.test("reports navigation inside a spread array argument", async ({ page }) => {
  console.log([, ...[await page.goto("/orders")]]);
});

pw.test("accepts an assertion after the navigation inside an array argument", async ({ page }) => {
  console.log([await page.goto("/orders"), await pw.expect(page).toHaveTitle("Orders")]);
});

pw.test("evaluates explicit awaits inside nested promise groups once", async ({ page }) => {
  await Promise.all([
    Promise.all([await page.goto("/orders"), await pw.expect(page).toHaveTitle("Orders")]),
  ]);
});

pw.test("skips dead statements and follows a definite assertion", async ({ page }) => {
  if (false) await page.goto("/unreachable");
  await page.goto("/orders");
  if (true) await pw.expect(page).toHaveTitle("Orders");
});

pw.test("follows only the reachable literal expression arms", async ({ page }) => {
  true ? 0 : await page.goto("/unreachable");
  await page.goto("/orders");
  console.log(false ? 0 : await pw.expect(page).toHaveTitle("Orders"));
});

pw.test("walks an awaited object initializer", async ({ page }) => {
  const result = { response: await page.goto("/orders") };
  console.log(result);
});

pw.test("walks an awaited array initializer", async ({ page }) => {
  const result = [await page.goto("/orders")];
  console.log(result);
});

pw.test("walks evaluated template substitutions", async ({ page }) => {
  console.log(`result: ${await page.goto("/orders")}`);
});

pw.test("evaluates the unconditional receiver of an optional chain", async ({ page }) => {
  (await page.goto("/orders"))?.status();
});

pw.test("evaluates an optional receiver inside a call argument", async ({ page }) => {
  console.log((await page.goto("/orders"))?.status());
});

pw.test("tracks the optional receiver of a variable initializer", async ({ page }) => {
  const status = (await page.goto("/orders"))?.status();
  console.log(status);
});

pw.test("tracks the left operand of a binary call argument", async ({ page }) => {
  console.log((await page.goto("/orders")) !== null);
});

pw.test("tracks a right operand of a binary variable initializer", async ({ page }) => {
  const loaded = null !== (await page.goto("/orders"));
  console.log(loaded);
});

pw.test("evaluates binary operands left to right", async ({ page }) => {
  console.log((await page.goto("/orders")) === (await pw.expect(page).toHaveTitle("Orders")));
});

pw.test("tracks an awaited navigation in a unary operand", async ({ page }) => {
  console.log(void (await page.goto("/orders")));
});
