import { defineConfig } from "@playwright/test";
import { mobileCleanProjects } from "../src/playwright-projects-clean";

export default defineConfig({ retries: 0, projects: [...mobileCleanProjects] });
