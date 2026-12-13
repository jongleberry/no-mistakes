import { test } from "@fixture/helpers";
import type { Options } from "@fixture/helpers";

const options: Options = { mode: "browse" };
void options;

test("opens the list", async ({ page }) => {
  await page.goto("/items");
});
