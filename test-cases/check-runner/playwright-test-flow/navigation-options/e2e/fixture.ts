import { expect, test as base } from "@playwright/test";

function wrap<T>(registrar: T): T {
  return registrar;
}

export const test = wrap(base);
export { expect };
