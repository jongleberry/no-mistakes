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
async function f9() {
  await f8();
  await f8();
}
async function f10() {
  await f9();
  await f9();
}
async function f11() {
  await f10();
  await f10();
}
async function f12() {
  await f11();
  await f11();
}
async function f13() {
  await f12();
  await f12();
}
async function f14() {
  await f13();
  await f13();
}
async function f15() {
  await f14();
  await f14();
}
async function f16() {
  await f15();
  await f15();
}
async function f17() {
  await f16();
  await f16();
}
async function f18() {
  await f17();
  await f17();
}
async function f19() {
  await f18();
  await f18();
}
async function f20() {
  await f19();
  await f19();
}
async function f21() {
  await f20();
  await f20();
}
async function f22() {
  await f21();
  await f21();
}
async function f23() {
  await f22();
  await f22();
}
async function f24() {
  await f23();
  await f23();
}
async function f25() {
  await f24();
  await f24();
}

async function assertDestination(page: any) {
  await expect(page.getByRole("heading")).toHaveText("Orders");
}

test("does not inspect an assertion beyond the per-test budget", async ({ page }) => {
  await page.goto("/orders");
  await f8();
  await f0();
  await assertDestination(page);
});

test("bounds helper inspection budget and satisfies an assertion afterwards", async ({ page }) => {
  await page.goto("/orders");
  await f25();
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("preserves pending navigation when the helper inspection budget is reached", async ({
  page,
}) => {
  await page.goto("/orders");
  await f25();
});
