import { defineConfig, mergeConfig } from "vitest/config";

const setupFiles = ["./setup.ts"];

export default mergeConfig(defineConfig({}), defineConfig({ test: { setupFiles } }));
