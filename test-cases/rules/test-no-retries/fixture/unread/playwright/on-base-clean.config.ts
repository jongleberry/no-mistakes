import { defineConfig } from "@playwright/test";
import base from "./base-clean.config";

// Quiet: the rule reads playwright/base-clean.config.ts itself.
export default defineConfig({ ...base, projects: base.projects });
