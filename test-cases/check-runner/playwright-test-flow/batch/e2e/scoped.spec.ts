import { runTask } from "../support/task";
runTask("prepare", () => console.log("ready"));
import { test } from "../support/registrar";
test("check project", async ({ page }) => {
  await page.goto("/");
});
