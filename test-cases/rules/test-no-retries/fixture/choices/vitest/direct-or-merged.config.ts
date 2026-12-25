import { mergeConfig } from "vitest/config";

const { env } = process;

const base = { test: { retry: 2 } };

export default env.DIRECT
  ? base
  : mergeConfig(
      base,
      env.ORDERS ? { test: { retry: 0 } } : {},
      env.INVOICES ? {} : {},
      env.RECEIPTS ? {} : {},
      env.REFUNDS ? {} : {},
      env.SHIPPING ? {} : {},
      env.STOCK ? {} : {},
      env.TAXES ? {} : {},
    );
