import { defineConfig } from "@playwright/test";
import { createChoice, createClean } from "../config/factories";

// Quiet: options.files names the module, and the rule reads both functions there.
export default defineConfig(createChoice(), createClean());
