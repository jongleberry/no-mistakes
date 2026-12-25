import { defineConfig } from "@playwright/test";

const { env } = process;

export default defineConfig(
  { retries: 2, workers: 1 },
  env.ORDERS ? { retries: 0, workers: 4 } : {},
  env.INVOICES ? { retries: 0, workers: 4 } : {},
  env.RECEIPTS ? { retries: 0, workers: 4 } : {},
  env.REFUNDS ? { retries: 0, workers: 4 } : {},
  env.SHIPPING ? { retries: 0, workers: 4 } : {},
  env.STOCK ? { retries: 0, workers: 4 } : {},
  env.TAXES ? { retries: 0, workers: 4 } : {},
);
