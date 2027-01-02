import { test } from "@playwright/test";
import { visit } from "atlas-tools";

async function tour(tab, options) {
  await visit(tab, "/jetty", options);
  await tab.waitForURL("/jetty");
  await tab.click("button", options);
}

test("reuse", async ({ page }) => {
  await tour(page, { trial: false });
});
