import { test } from "@playwright/test";
function path() {
  if (process.env.A) return "/a";
}
test("default", async ({ page }) => {
  const open = (url = "/b") => page.goto(url);
  await open(path());
});
