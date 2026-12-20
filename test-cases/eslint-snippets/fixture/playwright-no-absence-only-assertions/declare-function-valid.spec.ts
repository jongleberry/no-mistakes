import { expect, test } from "@playwright/test";

declare function ambientDestination(): unknown;
declare function ambientStep(): Promise<void>;

function overloadedDestination(): unknown;
function overloadedDestination(fallback: string): unknown;
function overloadedDestination(fallback?: string): unknown {
  return fallback ?? null;
}

test("positive state is asserted after body-less declarations", async ({ page }) => {
  ambientDestination();
  overloadedDestination();
  await test.step("body-less step callback", ambientStep);
  await expect(page.getByRole("main")).toBeVisible();
  await expect(page.getByText("Something went wrong")).toBeHidden();
});
