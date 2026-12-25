import { defineConfig } from "@playwright/test";

function suite(name: string, options = {}) {
  return { name, testMatch: `${name}/**`, ...options };
}

export default defineConfig({
  projects: [suite("orders"), suite("invoices", { retries: 2 }), suite("refunds", { retries: 0 })],
});
