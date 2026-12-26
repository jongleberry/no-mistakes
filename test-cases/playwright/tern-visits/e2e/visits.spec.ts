import { ChangingPage, resetPage, shadowLog } from "./unsafe";
import { closed, tour, partial } from "./visits";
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
  two,
  conditional,
  inside,
} from "./visits";
import { direct as maybe } from "./ambiguous";
import { direct, Guide as ViaBarrel } from "./index";
import { Orders } from "./patched";
import { renamed, dynamic } from "./aliases";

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
test("second", async ({ page }) => {
  await two(page);
});
test("barrel", async ({ page }) => {
  await direct(page);
});
test("renamed", async ({ page }) => {
  await renamed(page);
});

test.describe("suite", () => {
  test("nested", async ({ page }) => {
    await inside(page);
  });
  test("combined", async ({ page }) => {
    const p = new ViaBarrel(page);
    await p.arrive();
    await renamed(page);
    await two(page);
  });
  test("conditional", async ({ page }) => {
    await conditional(page);
  });
  test("computed", async ({ page }) => {
    await dynamic(page);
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
    const renamed = async () => {};
    await renamed(page);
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
    await direct(page);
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

test("ambiguous export", async ({ page }) => {
  await maybe(page);
});

test("tour", async ({ page }) => {
  await tour(page);
});
test("partial", async ({ page }) => {
  await partial(page);
});
test("overwritten", async ({ page }) => {
  await resetPage(page);
});
test("local console", async ({ page }) => {
  await shadowLog(page);
});

test("page closed", async ({ page }) => {
  await closed(page);
});

test("replaced in barrel", async ({ page }) => {
  await new Orders(page).arrive();
});

test("changed during options", async ({ page }) => {
  await new ChangingPage(page).arrive();
});
