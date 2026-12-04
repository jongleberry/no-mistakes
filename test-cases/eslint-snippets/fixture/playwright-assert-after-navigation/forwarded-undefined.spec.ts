import { expect, test, type Page } from "@playwright/test";

test("uses a default after forwarding undefined through a helper", async ({ page }) => {
  async function open(destination = page) {
    await destination.goto("/forwarded");
  }
  async function forward(destination: Page | undefined) {
    await open(destination);
  }
  await forward(undefined);
});

test("uses a destructured default after forwarding undefined", async ({ page }) => {
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/forwarded-property");
  }
  async function forward(destination: Page | undefined) {
    await open({ destination });
  }
  await forward(void 0);
});

test("does not substitute the default for a forwarded unknown", async ({ page }) => {
  async function verify(destination = page) {
    await expect(destination).toHaveTitle("Orders");
  }
  async function forward(destination: Page | undefined) {
    await verify(destination);
  }
  await page.goto("/unknown");
  await forward(getDestination());
});

declare function getDestination(): Page | undefined;
