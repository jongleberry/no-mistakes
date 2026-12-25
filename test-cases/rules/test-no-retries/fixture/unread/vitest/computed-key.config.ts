import { defineConfig } from "vitest/config";

const key = process.env.CI ? "retry" : "bail";

export default defineConfig({ test: { globals: true, [key]: 2 } });
