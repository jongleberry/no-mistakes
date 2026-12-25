import { defineConfig } from "@playwright/test";
import { createOptions } from "../config/options";

// Quiet: options.files names the module, which exports with `export { ... }`.
export default defineConfig(createOptions());
