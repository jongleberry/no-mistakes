import { defineConfig } from "vitest/config";
import { testOptions } from "../src/make";

export default defineConfig({ test: process.env.CI ? testOptions : { retry: 0 } });
