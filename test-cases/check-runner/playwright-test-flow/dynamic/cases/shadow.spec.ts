import { test } from "./fixture";
import { fallback } from "./helpers";

async function parameter(page, enter) {
  await enter(page);
}

test("parameter", async ({ page }) => {
  const { enter } = await import("./actions");
  await parameter(page, unknown);
});

test("block", async ({ page }) => {
  const { enter } = await import("./actions");
  if (flag) {
    const enter = unknown;
    await enter(page);
  }
});

test("later constant", async ({ page }) => {
  const { enter: earlier } = await import("./actions");
  const enter = unknown;
  await enter(page);
});

test("supplied override", async ({ page }) => {
  await fallback(page, options);
});
