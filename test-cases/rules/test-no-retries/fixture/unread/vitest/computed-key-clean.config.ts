import { defineConfig } from "vitest/config";

const key = process.env.CI ? "retry" : "bail";

export default defineConfig({ test: { [key]: 2, retry: 0 } });
