import { defineConfig } from "@playwright/test";
import { mobileProjects } from "../src/playwright-projects";

export default defineConfig({ retries: 0, projects: [...mobileProjects] });
