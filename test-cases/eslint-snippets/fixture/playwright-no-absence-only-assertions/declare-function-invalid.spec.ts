import { expect, test } from "@playwright/test";

declare function getDestination(): unknown;

test("body-less declarations do not hide absence-only assertions", async ({ page }) => {
  const destination = getDestination();
  void destination;
  await expect(page.getByText("Something went wrong")).toBeHidden();
});
