import { defineConfig, mergeConfig } from "vitest/config";

const withDefaults = (config: object) => defineConfig(config);

export default mergeConfig(withDefaults({}), { test: { retry: 0 } });
