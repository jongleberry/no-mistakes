import { test } from "@playwright/test";
import { createOrder, randomSuffix } from "./seed";

const slug = randomSuffix();
const label = randomSuffix();
const name = randomSuffix();

test.beforeAll(async () => {
  await createOrder({ slug }); // report
  await createOrder({ slug: label }); // report
  await createOrder({ name: "fixed" });
});

test.beforeAll(async () => {
  const slug = randomSuffix();
  await createOrder({ slug });
});

test("shows the order", async ({ page }) => {
  await page.goto(`/orders/${name}`);
});
