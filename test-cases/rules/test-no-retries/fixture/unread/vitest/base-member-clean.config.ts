import { defineConfig } from "vitest/config";
import base from "./shared-base.config";

// Quiet: the rule reads `test` in vitest/shared-base.config.ts.
export default defineConfig({ test: { ...base.test, globals: true } });
