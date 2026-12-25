import { defineConfig } from "vitest/config";

export default defineConfig({ test: process.env.CI ? { retry: 2 } : { retry: 0 } });
