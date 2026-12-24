import { defineConfig } from "@playwright/test";

const { env } = process;

const flaky = { retries: 2 };

const shared = defineConfig(
  env.ORDERS ? flaky : {},
  { retries: 0 },
  env.INVOICES ? flaky : {},
  env.RECEIPTS ? { timeout: 1000 } : {},
  env.REFUNDS ? { timeout: 2000 } : {},
  env.SHIPPING ? { timeout: 3000 } : {},
  env.STOCK ? { timeout: 4000 } : {},
  env.TAXES ? { timeout: 5000 } : {},
);

export default defineConfig(
  shared,
  env.ORDERS ? { timeout: 1500 } : {},
  env.INVOICES ? { timeout: 2500 } : {},
  env.RECEIPTS ? { timeout: 3500 } : {},
  env.REFUNDS ? { timeout: 4500 } : {},
  env.SHIPPING ? { timeout: 5500 } : {},
  env.STOCK ? { timeout: 6500 } : {},
  env.TAXES ? { timeout: 7500 } : {},
);
