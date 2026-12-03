import { expect, test } from "@playwright/test";

async function f0() {}
async function f1() {
  await f0();
  await f0();
}
async function f2() {
  await f1();
  await f1();
}
async function f3() {
  await f2();
  await f2();
}
async function f4() {
  await f3();
  await f3();
}
async function f5() {
  await f4();
  await f4();
}
async function f6() {
  await f5();
  await f5();
}
async function f7() {
  await f6();
  await f6();
}
async function f8() {
  await f7();
  await f7();
}

async function consumeBudget() {
  await f8();
  await f0();
}

async function assertDestination(page: any) {
  await expect(page.getByRole("heading")).toHaveText("Orders");
}

test("consume file budget 1", consumeBudget);
test("consume file budget 2", consumeBudget);
test("consume file budget 3", consumeBudget);
test("consume file budget 4", consumeBudget);
test("consume file budget 5", consumeBudget);
test("consume file budget 6", consumeBudget);
test("consume file budget 7", consumeBudget);
test("consume file budget 8", consumeBudget);
test("consume file budget 9", consumeBudget);
test("consume file budget 10", consumeBudget);
test("consume file budget 11", consumeBudget);
test("consume file budget 12", consumeBudget);
test("consume file budget 13", consumeBudget);
test("consume file budget 14", consumeBudget);
test("consume file budget 15", consumeBudget);
test("consume file budget 16", consumeBudget);

test("does not inspect an assertion beyond the file budget", async ({ page }) => {
  await page.goto("/orders");
  await assertDestination(page);
});
