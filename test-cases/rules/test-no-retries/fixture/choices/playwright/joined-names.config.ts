import { defineConfig } from "@playwright/test";

const { env } = process;

export default defineConfig({
  projects: [
    defineConfig(
      env.ORDERS ? {} : {},
      env.INVOICES ? {} : {},
      env.RECEIPTS ? {} : {},
      env.REFUNDS ? {} : {},
      env.SHIPPING ? {} : {},
      env.STOCK ? {} : {},
      env.GRID ? { name: "local", retries: 2 } : { name: "remote-grid", retries: 0 },
    ),
  ],
});
