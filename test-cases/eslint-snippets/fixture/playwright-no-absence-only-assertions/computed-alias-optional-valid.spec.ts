import * as pw from "@playwright/test";
import { test } from "@playwright/test";

const expectKey = "expect";
const pollKey = "poll";
const { [expectKey]: namedExpect } = pw;
let configuredExpect = namedExpect.configure({ timeout: 1000 });

test("positive assertions via computed key, let alias, and optional soft keep test valid", async ({
  page,
}) => {
  await configuredExpect(page.locator("main")).toBeVisible();
  await pw[expectKey]?.soft(page.locator("nav")).toBeVisible();
  await pw[expectKey][pollKey](() => page.locator(".count").textContent()).toBe("1");
  await pw[expectKey](page.locator(".banner")).toBeHidden();
});
