import { defineConfig } from "@playwright/test";

const suites = [{ name: "orders" }, { name: "invoices", retries: 0 }];

export default defineConfig({
  projects: suites.map((suite) => ({ name: suite.name, retries: suite.retries })),
});
