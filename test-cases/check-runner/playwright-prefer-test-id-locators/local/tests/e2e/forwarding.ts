import { test as base } from "@playwright/test";

export function test(title, body) {
  base(title, body);
}

test.beforeEach = base.beforeEach;
