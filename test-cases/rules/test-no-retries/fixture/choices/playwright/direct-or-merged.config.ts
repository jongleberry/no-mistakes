import { defineConfig } from "@playwright/test";

const { env } = process;

const base = { workers: 1 };

export default env.DIRECT
  ? base
  : defineConfig(
      base,
      env.ORDERS ? { workers: 4 } : {},
      env.INVOICES ? {} : {},
      env.RECEIPTS ? {} : {},
      env.REFUNDS ? {} : {},
      env.SHIPPING ? {} : {},
      env.STOCK ? {} : {},
      env.TAXES ? {} : {},
    );
