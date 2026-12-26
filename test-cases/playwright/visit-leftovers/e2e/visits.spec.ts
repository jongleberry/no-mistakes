import { test } from "@playwright/test";
import { visit, Masked, partial, local, openRoost, View, Room } from "./navigation";

test("control", async ({ page }) => {
  for (const item of items) await visit(page);
  for (const key in keys) await visit(page);
  for (;;) { await visit(page); break; }
  while (ready) await visit(page);
  do { await visit(page); } while (ready);
  try {
    await visit(page);
  } catch {
    await visit(page);
  } finally {
    await visit(page);
  }
  switch (mode) {
    case 1:
      await visit(page);
      break;
    default:
      await visit(page);
  }
});
test("masked", async ({ page }) => {
  await new Masked(page).arrive();
});
test("partial", async ({ page }) => {
  await partial(page, url);
});
test("local", async ({ page }) => {
  await local(page);
});
test("alias", async ({ page }) => {
  await openRoost(page);
});
test("class", async ({ page }) => {
  await new View(page).arrive();
});
test("renamed", async ({ page }) => {
  await new Room(page).arrive();
});

import { Declared, unstable } from "./navigation";
test("declared", async ({ page }) => {
  await new Declared(page).arrive();
});
test("unstable", async ({ page }) => {
  await unstable(page);
});
