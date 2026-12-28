import { test as base } from "@playwright/test";
import { navigateTo } from "../nav.mts";

const pageOverride = base.extend({
  page: async ({ page }, use) => {
    await use(page);
  },
});
const contextOverride = base.extend({
  context: async ({ context }, use) => {
    await use(context);
  },
});
const browserOverride = base.extend({
  browser: async ({ browser }, use) => {
    await use(browser);
  },
});
const contextOptionsOverride = base.extend({
  contextOptions: async ({ contextOptions }, use) => {
    await use(contextOptions);
  },
});
const baseURLOverride = base.extend({
  baseURL: async ({ baseURL }, use) => {
    await use(baseURL);
  },
});

pageOverride("page override keeps the page", async ({ page }) => {
  await navigateTo(page, "/profile");
});

contextOverride("context override keeps the page", async ({ page }) => {
  await navigateTo(page, "/profile");
});

browserOverride("browser override keeps the page", async ({ page }) => {
  await navigateTo(page, "/profile");
});

contextOptionsOverride("context options override keeps the page", async ({ page }) => {
  await navigateTo(page, "/profile");
});

baseURLOverride("baseURL override keeps the page", async ({ page }) => {
  await navigateTo(page, "/profile");
});

pageOverride("renamed overridden page", async ({ page: tab }) => {
  await navigateTo(tab, "/profile");
});

pageOverride("destructured overridden page", async (fixtures) => {
  await navigateTo(fixtures.page, "/profile");
});

pageOverride("methods of an overridden page are not destinations", async ({ page }) => {
  await navigateTo(page, page.locator("a"), "/profile");
  await navigateTo(page, page.context(), "/profile");
});

pageOverride("unreadable destination before a literal still warns", async ({ page }) => {
  await navigateTo(page, process.env.DESTINATION, "/profile");
});
