import { test as base } from "@playwright/test";

export function makeTest(options) {
  return base.extend(options);
}

export function test(title, body) {
  base(title, async (args) => body(args));
}
