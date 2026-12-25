import { defineConfig } from "vitest/config";

const withDefaults = (config: object) => defineConfig(config);

export default withDefaults({ test: { retry: 2 } });
