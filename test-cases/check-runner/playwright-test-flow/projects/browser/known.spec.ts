// no-mistakes-disable-next-line playwright-test-flow -- fixture checks unused suppression auditing
import { test } from "../registrar";

test("opens an order", async ({ page }) => {
  await page.goto("/orders");
});
