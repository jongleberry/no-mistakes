import { test } from "@playwright/test";
import { visit, withSession } from "example-browser";

test("opens red", async ({ browser }) => {
  await withSession(async (client) => visit(client, "/red"));
  await visit(browser);
  await visit(browser, undefined);
  const context = await browser.newContext();
  await visit(await context.newPage(), "/red");
});
