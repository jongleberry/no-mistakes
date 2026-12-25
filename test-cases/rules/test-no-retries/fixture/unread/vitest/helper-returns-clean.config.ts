import { defineConfig } from "vitest/config";

function overrides() {
  if (process.env.LOCAL) return { globals: true };
}

export default defineConfig({ test: { ...overrides(), retry: 0 } });
