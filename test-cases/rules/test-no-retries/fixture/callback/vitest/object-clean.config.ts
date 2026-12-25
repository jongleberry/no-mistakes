import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({ test: { retry: 0 } }));
