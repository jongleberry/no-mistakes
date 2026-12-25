import { defineConfig } from "vitest/config";

// Without LOCAL the helper returns nothing, so the count of 2 applies.
function overrides() {
  if (process.env.LOCAL) return { retry: 0 };
}

export default defineConfig({ test: { retry: 2, ...overrides() } });
