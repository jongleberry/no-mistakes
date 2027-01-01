import { expect } from "@playwright/test";
import { delegate } from "atlas-tools";

export async function visit(page, path) {
  await page.goto(path);
  await page.waitForURL(path);
}

export async function visitOpaque(page, path) {
  const { make } = await import("./cat");
  await page.goto(path);
  await expect(page).toHaveURL(path);
  return make(page);
}

export async function visitClick(page, path) {
  const { make } = await import("./cat");
  await page.goto(path);
  await page.waitForURL(path);
  await page.getByRole("button").click();
}

export async function visitBare(page, path) {
  await page.goto(path);
}

export async function visitForward(page, path) {
  await page.goto(path);
  await delegate(page);
}

export async function visitTwice(page, path) {
  await visit(page, "/public");
  await visit(page, path);
  await page.getByRole("button").click();
}

export async function prefix(page, path) {
  await page.goto("/private");
  await delegate(page);
}

export async function twiceThenUnknown(page, path) {
  await page.goto("/one");
  await page.goto(path);
  await delegate(page);
}

export class Lobby {
  constructor(readonly page) {}

  async visit() {
    await this.page.goto("/bay");
    await this.page.waitForURL("/bay");
  }

  async enter() {
    await this.visit();
  }
}
