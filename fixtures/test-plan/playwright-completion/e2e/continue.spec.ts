import { test } from "@playwright/test";
function target(id: number) {
  outer: inner: do {
    for (const value of [id]) { if (value) continue outer; }
    for (const key in { id }) { if (key) continue; }
    return "/one";
  } while (false);
}
test("continue", async ({ page }) => {
  const open = (url = "/other") => page.goto(url);
  await open(target(1));
});
