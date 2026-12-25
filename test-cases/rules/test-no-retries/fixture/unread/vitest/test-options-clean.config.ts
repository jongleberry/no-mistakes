import { defineConfig } from "vitest/config";
import { testOptions } from "../src/make";

export default defineConfig({ test: { ...testOptions, retry: 0 } });
