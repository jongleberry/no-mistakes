import { defineConfig } from "@playwright/test";

const suites = [{ name: "orders", retries: 2, timeout: 5000 }];

// The callback leaves the count out, and `retries: 0` applies.
export default defineConfig({
  retries: 0,
  projects: suites.map(({ name, retries: attempts, timeout }) => ({ name, timeout, metadata: { attempts } })),
});
