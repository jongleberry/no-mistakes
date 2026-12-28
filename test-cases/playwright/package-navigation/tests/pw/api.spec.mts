import { expect, test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("Playwright objects before a path", async ({ page, context, browser, request }) => {
  const p = await page.context().newPage();
  await navigateTo(p, "/profile");
  const [popup] = await Promise.all([page.waitForEvent("popup"), page.click("a")]);
  await navigateTo(popup, "/profile");
  await navigateTo(page, page.locator("a"), "/profile");
  const link = page.getByRole("link");
  await navigateTo(page, link, "/profile");
  await navigateTo(page, expect, "/profile");
  await navigateTo(page, context, browser, request, "/profile");
  const [frame] = popup.frames();
  await navigateTo(frame, "/profile");
  const { request: client } = page.context();
  await navigateTo(page, client, await page.waitForRequest("**/*"), "/profile");
  const other = await browser.newContext();
  const tab = await other.newPage();
  await navigateTo(tab, tab.mainFrame().locator("a").first(), other.browser(), "/profile");
  const [existing] = other.pages();
  await navigateTo(existing, "/profile");
});

test("Playwright factories and events", async ({ playwright, page }) => {
  const browser = await playwright.chromium.launch();
  const [context] = browser.contexts();
  const tab = await context.waitForEvent("page");
  const [entry] = await tab.frameLocator("iframe").getByText("item").all();
  await navigateTo(tab, browser, context, entry, "/profile");
  const frame = await page.waitForEvent("frameattached");
  const [child] = frame.childFrames();
  await navigateTo(child, await page.waitForEvent("request"), "/profile");
  const response = await page.waitForEvent("response");
  await navigateTo(page, response.request(), await page.waitForResponse("**/*"), "/profile");
  const client = await playwright.request.newContext();
  await navigateTo(page, await client.get("/api"), "/profile");
});
