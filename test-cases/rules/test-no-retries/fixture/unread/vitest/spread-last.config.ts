import { defineConfig } from "vitest/config";
import { testOptions } from "../src/make";

// The spread comes last, so it can replace the zero.
export default defineConfig({ test: { retry: 0, ...testOptions } });
