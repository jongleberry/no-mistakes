import { expect, test, type Page } from "@playwright/test";

test("uses the default for an undefined property", async ({ page }) => {
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/undefined");
  }
  await open({ destination: undefined });
});

test("uses the default for a void property", async ({ page }) => {
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/void");
  }
  await open({ destination: void 0 });
});

test("uses the default for an undefined constant", async ({ page }) => {
  const missing = undefined;
  async function open({ destination = page }: { destination?: Page }) {
    await destination.goto("/alias");
  }
  await open({ destination: missing });
});

test("does not default an unknown property", async ({ page }) => {
  async function verify({ destination = page }: { destination?: Page }) {
    await expect(destination).toHaveTitle("Orders");
  }
  const unknown = getDestination();
  await page.goto("/unknown");
  await verify({ destination: unknown });
});

test("does not default a shadowed undefined", async ({ page }) => {
  async function verify({ destination = page }: { destination?: Page }) {
    await expect(destination).toHaveTitle("Orders");
  }
  const undefined = getDestination();
  await page.goto("/shadowed");
  await verify({ destination: undefined });
});

declare function getDestination(): Page | undefined;
