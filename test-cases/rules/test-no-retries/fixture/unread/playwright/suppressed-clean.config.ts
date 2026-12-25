import { defineConfig } from "@playwright/test";
import { baseOptions } from "../src/options";

// no-mistakes-disable-next-line test-no-retries -- the base sets no retries
export default defineConfig(baseOptions);
