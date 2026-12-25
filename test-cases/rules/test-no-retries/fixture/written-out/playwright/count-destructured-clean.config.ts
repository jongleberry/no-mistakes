import { defineConfig } from "@playwright/test";

const suites = [{ name: "orders" }, { name: "invoices", attempts: 0, timeout: 5000 }];

export default defineConfig({
  projects: suites.map(({ name, attempts = 0, ...rest }) => ({ name, retries: attempts, ...rest })),
});
