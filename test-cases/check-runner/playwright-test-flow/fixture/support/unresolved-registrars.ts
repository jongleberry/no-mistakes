import { test as base } from "@playwright/test";

import { withSetup } from "./with-setup";

export const selected = process.env.ORDERS_SETUP ? base.extend({}) : base;
export const wrapped = withSetup(base);

export function makeRegistrar() {
  return base.extend({});
}
