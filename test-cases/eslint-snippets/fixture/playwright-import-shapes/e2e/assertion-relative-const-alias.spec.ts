declare const loc: unknown;

import { expect } from "./fixtures";
const check = expect;
check(loc).toBeVisible({ timeout: 30000 });

import { expect as otherExpect } from "chai";
{
  const expect = otherExpect;
  expect(loc).toBeVisible({ timeout: 30000 });
}
