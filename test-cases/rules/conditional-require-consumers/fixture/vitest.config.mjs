import { defineConfig } from "vitest/config";

export default defineConfig({ test: { globals: true, include: ["src/**/*.test.js", "tests/**/*.test.js"] } });
