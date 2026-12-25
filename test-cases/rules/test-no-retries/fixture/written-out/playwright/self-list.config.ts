import { defineConfig } from "@playwright/test";

// The list is made from itself, so the rule stops and reports it.
const all = all.filter(Boolean);

export default defineConfig({ projects: all });
