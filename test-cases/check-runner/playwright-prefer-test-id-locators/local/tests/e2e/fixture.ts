import { test as base } from "@playwright/test";

export const customTest = base.extend({});
export function makeTest() {
  return base.extend({});
}

export function makeMiddleware() {
  return (name, callback) => callback({});
}
