import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./declared-callback.config";

// Quiet: the rule reads vitest/declared-callback.config.ts itself.
export default defineConfig((env) =>
  mergeConfig(viteConfig(env), { test: { globals: true } }),
);
