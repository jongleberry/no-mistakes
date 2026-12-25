import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) =>
  mode === "ci" ? { test: { reporters: ["default"] } } : { test: { reporters: ["junit"] } },
);
