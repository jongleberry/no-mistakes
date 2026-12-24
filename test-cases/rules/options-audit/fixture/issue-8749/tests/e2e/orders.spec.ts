import { expect, test } from "@playwright/test";
import nock from "nock";

test("lists orders", async ({ page }) => {
  nock("https://orders.example").get("/orders").reply(200, []);
  await page.goto("/orders");
  await expect(page.getByRole("list")).toBeVisible();
});
