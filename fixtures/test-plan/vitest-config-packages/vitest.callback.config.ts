import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  test: { projects: ["packages/*"], retry: mode === "ci" ? 2 : 0 },
}));
