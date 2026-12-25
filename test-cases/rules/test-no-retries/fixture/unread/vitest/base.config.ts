import { defineConfig } from "vitest/config";

// Reported here, where the count is written.
export default defineConfig({ test: { retry: 2 } });
