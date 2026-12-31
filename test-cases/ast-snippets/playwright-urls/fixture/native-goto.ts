import { test } from "@playwright/test";
import { router } from "example-browser";

test("fixture receivers", async (fixtures) => {
  const context = await fixtures.browser.newContext();
  const popup = await context.newPage();
  await popup.goto("/popup");
  await popup.goto("relative");
  const p = fixtures.page;
  await p.goto("/alias");
  const unrelated = p.locator("button");
  await unrelated.click();
  {
    const popup = router;
    await popup.goto("/ignored", "/external");
  }
});
