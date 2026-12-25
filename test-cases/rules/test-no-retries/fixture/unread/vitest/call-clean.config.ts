import { defineConfig, mergeConfig } from "vitest/config";
import { makeConfig } from "../src/make";

export default mergeConfig(makeConfig(), defineConfig({ test: { retry: 0 } }));
