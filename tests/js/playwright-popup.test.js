// no-mistakes-disable-file test-correspondence -- validates the static popup fixture against Chromium, with no JS source module
const { join } = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright");

const home = pathToFileURL(join(__dirname, "../../fixtures/playwright-popup/home.html"));
const orders = new URL("orders.html", home);

test("confirms navigation on the popup while its parent stays home", async () => {
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto(home.href);

    const opened = page.waitForEvent("popup");
    await page.getByRole("link", { name: "Open orders" }).click();
    const popup = await opened;
    await popup.goto(orders.href);

    expect(popup.url()).toBe(orders.href);
    expect(await popup.title()).toBe("Orders");
    expect(page.url()).toBe(home.href);
    expect(await page.title()).toBe("Home");
  } finally {
    await browser.close();
  }
});
