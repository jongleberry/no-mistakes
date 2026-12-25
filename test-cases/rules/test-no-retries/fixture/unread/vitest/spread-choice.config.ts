import { defineConfig } from "vitest/config";

const { env } = process;

export default defineConfig({ test: { retry: 0, ...(env.CI && { retry: 2 }) } });
