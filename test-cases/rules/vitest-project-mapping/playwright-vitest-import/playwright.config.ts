import { defineConfig } from "@playwright/test";
import { createConfig, validateTimeouts } from "./playwright-helpers";
export default validateTimeouts(defineConfig(createConfig({ retries: 0 })));
