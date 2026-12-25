import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) =>
  mode === "ci" ? { test: { retry: 3 } } : { test: { retry: 0 } },
);
