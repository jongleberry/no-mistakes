import { defineConfig } from "vitest/config";

const withDefaults = (config: object) => defineConfig({ clearScreen: false, ...config });

export default withDefaults({ test: { retry: 2 } });
