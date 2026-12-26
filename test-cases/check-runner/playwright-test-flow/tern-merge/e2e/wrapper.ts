import type { test } from "@playwright/test";

export function mergeTests(input: typeof test) {
  return input;
}
