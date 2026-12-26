import { test } from "@playwright/test";
import {
  Aviary,
  Conditional,
  Getter,
  Overwritten,
  Derived,
  Field,
  Guide,
  Masked,
  changed,
  Wrong,
  computed,
  conditional,
  inside,
} from "./visits";

test("stored", async ({ page }) => {
  const p = new Aviary(page);
  await p.arrive();
});
test("field", async ({ page }) => {
  await new Field(page).arrive();
});
test("assigned", async ({ page }) => {
  await new Guide(page).arrive();
});
test.describe("suite", () => {
  test("nested", async ({ page }) => {
    await inside(page);
  });
  test("combined", async ({ page }) => {
    const p = new Guide(page);
    await p.arrive();
  });
  test("conditional", async ({ page }) => {
    await conditional(page);
  });
  test("computed", async ({ page }) => {
    await computed(page);
  });
  test("other page", async ({ page, context }) => {
    await new Wrong(page, await context.newPage()).arrive();
  });
  test("reassigned", async ({ page }) => {
    let p = new Aviary(page);
    p = new Aviary(page);
    await p.arrive();
  });
  test("shadow", async ({ page }) => {
    const inside = async () => {};
    await inside(page);
  });
});

test("masked", async ({ page }) => {
  await new Masked(page).arrive();
});
test("changed page", async ({ page }) => {
  await changed(page);
});
test.describe.skip("disabled", () => {
  test("disabled", async ({ page }) => {
    await inside(page);
  });
});

test.describe("local registrar", () => {
  const test = (...args: unknown[]) => {};
  test("shadowed test", async ({ page }) => {
    await inside(page);
  });
});

test("conditional caller", async ({ page }) => {
  if (process.env.OPEN) {
    await inside(page);
  }
});

test("unproven constructors", async ({ page }) => {
  await new Conditional(page).arrive();
  await new Derived(page).arrive();
  await new Getter(page).arrive();
  await new Overwritten(page).arrive();
});
test("method replaced on instance", async ({ page }) => {
  const p = new Aviary(page);
  p.arrive = async () => {};
  await p.arrive();
});
