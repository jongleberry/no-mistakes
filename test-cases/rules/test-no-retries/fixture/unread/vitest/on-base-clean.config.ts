import { defineConfig, mergeConfig } from "vitest/config";
import base from "./base.config";

// Quiet: the rule reads vitest/base.config.ts itself.
export default mergeConfig(base, defineConfig({ test: { globals: true } }));
